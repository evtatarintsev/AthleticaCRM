import {
  createTypeSpecLibrary,
  emitFile,
  getDiscriminatedUnion,
  getDoc,
  isArrayModelType,
  isErrorModel,
  isNullType,
  isRecordModelType,
  isTemplateDeclaration,
  paramMessage,
  resolvePath,
  type DecoratorContext,
  type DiagnosticTarget,
  type EmitContext,
  type Enum,
  type Interface,
  type JSONSchemaType,
  type Model,
  type ModelProperty,
  type Namespace,
  type Scalar,
  type Type,
  type Union,
  type Value,
} from "@typespec/compiler";
import { getAllHttpServices, getAuthenticationForOperation, type HttpOperation } from "@typespec/http";

// auth scheme -> context type its operations get and the resolver method that builds it from the request head
interface AuthContext {
  context: string;
  resolve: string;
}

export interface AxumEmitterOptions {
  "output-dir"?: string; // relative to the emitter output dir, or absolute
  // path of the support module (Call, body/query decoding, responses) as seen from the generated modules
  support?: string;
  "auth-resolver"?: string; // trait the routes functions take: Arc<R: AuthResolver>
  "auth-contexts"?: Record<string, AuthContext>;
  "void-status"?: number; // status of a `void` response; an explicit @statusCode in the spec wins
  "void-body"?: "none" | "unit"; // "unit" responds `{}`
}

export const $lib = createTypeSpecLibrary({
  name: "typespec-axum-emitter",
  diagnostics: {
    unsupported: {
      severity: "error",
      messages: { default: paramMessage`Not supported by the axum emitter yet: ${"what"}` },
    },
  },
  emitter: {
    options: {
      type: "object",
      additionalProperties: false,
      properties: {
        "output-dir": { type: "string", nullable: true },
        support: { type: "string", nullable: true },
        "auth-resolver": { type: "string", nullable: true },
        "auth-contexts": {
          type: "object",
          additionalProperties: {
            type: "object",
            properties: { context: { type: "string" }, resolve: { type: "string" } },
            required: ["context", "resolve"],
          },
          required: [],
          nullable: true,
        },
        "void-status": { type: "integer", nullable: true },
        "void-body": { type: "string", enum: ["none", "unit"], nullable: true },
      },
    } as JSONSchemaType<AxumEmitterOptions>,
  },
});

const rustTypeKey = $lib.createStateSymbol("rustType");
const strictJsonKey = $lib.createStateSymbol("strictJson");
const recordKey = Symbol.for("TypeSpec.Contract.recordKey");

// not exported as `$rustType`: an exported `$` function would also register as a global decorator
function rustTypeDecorator(context: DecoratorContext, target: Scalar | Model | Enum | Union, path: string) {
  context.program.stateMap(rustTypeKey).set(target, path);
}

/** @internal */
export const $decorators = {
  "TypeSpec.Axum": {
    rustType: rustTypeDecorator,
    strictJson(context: DecoratorContext, target: Model) {
      context.program.stateSet(strictJsonKey).add(target);
    },
  },
};

// TypeSpec scalar -> Rust type; `variant` is set for scalars allowed in primitive (untagged) unions
interface ScalarInfo {
  rs: string;
  variant?: string;
}
const scalars: Record<string, ScalarInfo> = {
  string: { rs: "String", variant: "Str" },
  boolean: { rs: "bool", variant: "Bool" },
  int8: { rs: "i8" },
  int16: { rs: "i16" },
  int32: { rs: "i32", variant: "Int32" },
  int64: { rs: "i64", variant: "Int64" },
  uint32: { rs: "u32" },
  float32: { rs: "f32", variant: "Float32" },
  float64: { rs: "f64", variant: "Float64" },
  // jiff serde is laxer than kotlinx-datetime; an application binds its strict types with @rustType
  plainDate: { rs: "jiff::civil::Date" },
  plainTime: { rs: "jiff::civil::Time" },
  // shortcut: offsetDateTime maps to Timestamp and drops the offset, as the Athletica contracts do
  offsetDateTime: { rs: "jiff::Timestamp" },
  utcDateTime: { rs: "jiff::Timestamp" },
  bytes: { rs: "Vec<u8>" },
};
// untagged deserialization tries variants in order: a JSON string goes to the string variant,
// narrower numbers come first, so 1 decodes as Int32 rather than Float64
const unionOrder = ["string", "boolean", "int32", "int64", "float32", "float64"];

const keywords = new Set(
  "as async await break const continue crate dyn else enum extern false fn for gen if impl in let loop match mod move mut pub ref return static struct super trait true try type unsafe use where while abstract become box do final macro override priv typeof unsized virtual yield".split(
    " ",
  ),
);
// `self`, `Self`, `super` and `crate` cannot be raw identifiers
const unrawable = new Set(["self", "Self", "super", "crate"]);
const ident = (name: string) => (unrawable.has(name) ? `${name}_` : keywords.has(name) ? `r#${name}` : name);
const words = (name: string) =>
  name
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2")
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean);
const snake = (name: string) => words(name).map((w) => w.toLowerCase()).join("_");
const pascal = (name: string) =>
  words(name)
    .map((w) => (w === w.toUpperCase() ? w[0] + w.slice(1).toLowerCase() : w[0].toUpperCase() + w.slice(1)))
    .join("");
const validIdent = (name: string) => /^[A-Za-z_][A-Za-z0-9_]*$/.test(name);
const lastSegment = (path: string) => path.split("::").pop()!;
const generic = (type: string, inner: string) => `${type}<${inner}>`;

export async function $onEmit(context: EmitContext<AxumEmitterOptions>) {
  const { program, options } = context;
  const unsupported = (what: string, target: DiagnosticTarget) =>
    $lib.reportDiagnostic(program, { code: "unsupported", format: { what }, target });

  // `use` paths needed by the file currently being generated; reset before each file
  let used = new Set<string>();

  function scalarInfo(scalar: Scalar): ScalarInfo | undefined {
    for (let s: Scalar | undefined = scalar; s; s = s.baseScalar) if (scalars[s.name]) return scalars[s.name];
    return undefined;
  }

  function nonNull(type: Type): Type {
    if (type.kind !== "Union" || type.name) return type;
    const variants = [...type.variants.values()].map((v) => v.type).filter((t) => !isNullType(t));
    return variants.length === 1 ? variants[0] : type;
  }

  const boundTo = (type: Type): string | undefined => program.stateMap(rustTypeKey).get(type);
  const strictJson = new Set<Type>();
  function markStrictJson(type: Type) {
    if (strictJson.has(type) || boundTo(type)) return;
    strictJson.add(type);
    if (type.kind === "Model") {
      if (type.indexer) markStrictJson(type.indexer.value);
      for (const prop of props(type)) markStrictJson(prop.type);
    } else if (type.kind === "Union") {
      for (const variant of type.variants.values()) markStrictJson(variant.type);
    }
  }
  for (const type of program.stateSet(strictJsonKey)) markStrictJson(type);

  // `///` doc comment from the spec's doc comments / @doc
  function docs(type: Type, indent = ""): string {
    const doc = getDoc(program, type);
    if (!doc) return "";
    return doc
      .split("\n")
      .map((l) => `${indent}///${l ? ` ${l}` : ""}\n`)
      .join("");
  }

  // a type path: std/primitive names stay as they are, other paths get a `use` and their last segment,
  // unless the short name is taken by a generated type or another path: then the full path is written
  function usePath(path: string): string {
    if (!path.includes("::")) return path;
    const short = lastSegment(path);
    if (declared.has(short) || [...used].some((u) => u !== path && lastSegment(u) === short)) return path;
    used.add(path);
    return short;
  }

  function rustType(type: Type, target: DiagnosticTarget): string {
    const path = boundTo(type);
    if (path) return usePath(path);
    switch (type.kind) {
      case "Scalar": {
        const info = scalarInfo(type);
        if (info) return info.rs.includes("::") ? usePath(info.rs) : info.rs;
        unsupported(`scalar ${type.name}`, target);
        return "()";
      }
      case "Model":
        if (boundVariants.has(type)) {
          unsupported(`direct reference to ${type.name}, a variant of a @rustType union; bind it with @rustType too`, target);
          return "()";
        }
        if (isArrayModelType(type)) return generic("Vec", rustType(type.indexer.value, target));
        // Kotlin maps are LinkedHashMap: IndexMap keeps the order of keys in JSON as well
        if (isRecordModelType(type)) return generic(usePath("indexmap::IndexMap"), `String, ${rustType(type.indexer.value, target)}`);
        if (type.name) return type.name;
        unsupported("anonymous model, declare a named model", target);
        return "()";
      case "Enum":
        return type.name;
      case "Union": {
        if (type.name) return type.name;
        const inner = nonNull(type);
        // `T | null` is the only anonymous union we can express without a named enum
        if (inner !== type && type.variants.size === 2) return generic("Option", rustType(inner, target));
        unsupported("anonymous union, declare a named union", target);
        return "()";
      }
      case "String":
        return "String";
      case "Number":
        return Number.isInteger(type.value) ? "i32" : "f64";
      case "Boolean":
        return "bool";
      case "Intrinsic":
        if (type.name === "unknown") return usePath("serde_json::Value");
      // fallthrough
      default:
        unsupported(`type kind ${type.kind}`, target);
        return "()";
    }
  }

  // Rust expression for a spec value (a field or parameter default) of the given type
  function rustValue(value: Value, type: Type, target: DiagnosticTarget): string {
    const t = nonNull(type);
    // a non-null default of a nullable type
    const some = (expr: string) => (t !== type && value.valueKind !== "NullValue" ? `Some(${expr})` : expr);
    switch (value.valueKind) {
      case "NullValue":
        return "None";
      case "BooleanValue":
        return some(String(value.value));
      case "StringValue":
        return some(`String::from(${JSON.stringify(value.value)})`);
      case "NumericValue": {
        const n = value.value.toString();
        const rs = rustType(t, target);
        // a bound scalar (type with an invariant) is built by its smart constructor, like Kotlin's `X.from(n)`;
        // an invalid default fails like the Kotlin exception does: 500 on the request that needs it
        if (t.kind === "Scalar" && boundTo(t)) {
          return some(`match ${rs}::try_from(${n}) {\n        Ok(value) => value,\n        Err(err) => panic!("invalid default ${n}: {err}"),\n    }`);
        }
        return some(rs.startsWith("f") && !n.includes(".") ? `${n}.0` : n);
      }
      case "EnumValue":
        return some(`${rustType(t, target)}::${enumVariant(value.value.name)}`);
      case "ArrayValue": {
        const element = t.kind === "Model" && isArrayModelType(t) ? t.indexer.value : t;
        const items = value.values.map((v) => rustValue(v, element, target));
        return some(items.length ? `vec![${items.join(", ")}]` : "Vec::new()");
      }
      case "ObjectValue":
        if (t.kind === "Model" && isRecordModelType(t)) {
          if (value.properties.size) unsupported("non-empty record default", target);
          return some(`${usePath("indexmap::IndexMap")}::new()`);
        }
        // shortcut: object defaults only as `#{}`, i.e. the model with all its own defaults
        if (value.properties.size) unsupported("non-empty object default, use #{}", target);
        if (t.kind === "Model") defaultedModels.add(t);
        return some(`${rustType(t, target)}::default()`);
      default:
        unsupported(`default value of kind ${value.valueKind}`, target);
        return "None";
    }
  }

  // a default that equals Default::default() of the Rust type needs no function: `#[serde(default)]`
  function isZero(value: Value, type: Type): boolean {
    const t = nonNull(type);
    if (t !== type) return value.valueKind === "NullValue";
    switch (value.valueKind) {
      case "BooleanValue":
        return !value.value;
      case "StringValue":
        return value.value === "";
      case "NumericValue":
        return !(t.kind === "Scalar" && boundTo(t)) && value.value.asNumber() === 0;
      case "ArrayValue":
        return value.values.length === 0;
      case "ObjectValue":
        return value.properties.size === 0 && t.kind === "Model" && !boundTo(t);
      default:
        return false;
    }
  }

  const enumVariant = (name: string) => {
    const v = pascal(name);
    if (!validIdent(v)) unsupported(`enum member name ${name}`, program.getGlobalNamespaceType());
    return v;
  };
  function fieldName(name: string, target: DiagnosticTarget): string {
    const s = snake(name);
    if (!validIdent(s)) unsupported(`name ${name}`, target);
    return ident(s);
  }
  // `#[serde(rename = "...")]` when the JSON name is not the Rust one
  const renamed = (rust: string, json: string) => (rust.replace(/^r#/, "") === json ? [] : [`rename = ${JSON.stringify(json)}`]);

  // ---- models.rs ----

  function props(model: Model): ModelProperty[] {
    // shortcut: base model properties are flattened into the struct, no Rust inheritance
    return [...(model.baseModel ? props(model.baseModel) : []), ...model.properties.values()];
  }

  // model -> discriminator properties it drops: serde writes the tag of the union itself
  const variantOf = new Map<Model, string[]>();
  // variants of a @rustType union exist in the application together with the union
  const boundVariants = new Set<Model>();
  // models used as a `#{}` default get `impl Default`
  const defaultedModels = new Set<Model>();
  // default functions of the current file
  let defaultFns: string[] = [];

  interface Field {
    name: string;
    type: string;
    attrs: string[];
    // expression of the default value; None for an optional field without one
    init?: string;
    // the default is Default::default() of the type: `#[serde(default)]`, and the model may derive Default
    zero: boolean;
    prop: ModelProperty;
  }

  function fields(model: Model): Field[] {
    const dropped = variantOf.get(model) ?? [];
    return props(model)
      .filter((p) => !dropped.includes(p.name))
      .map((p) => {
        const name = fieldName(p.name, p);
        const key: Scalar | undefined = program.stateMap(recordKey).get(p);
        const inner = nonNull(p.type);
        let type: string;
        if (key && inner.kind === "Model" && isRecordModelType(inner)) {
          const record = generic(usePath("indexmap::IndexMap"), `${rustType(key, p)}, ${rustType(inner.indexer.value, p)}`);
          type = inner === p.type ? record : generic("Option", record);
        } else {
          type = rustType(p.type, p);
        }
        const attrs = renamed(name, p.name);
        const stringEnum = strictJson.has(model) && nonNull(p.type).kind === "Enum";
        let init: string | undefined;
        let zero = false;
        if (p.defaultValue) {
          // `x?: T = v` is a field with a default: a missing field takes it, an explicit null is an error
          init = rustValue(p.defaultValue, p.type, p);
          zero = isZero(p.defaultValue, p.type);
          if (zero) {
            attrs.push("default");
          } else {
            const fn = `default_${snake(model.name)}_${snake(p.name)}`;
            defaultFns.push(`fn ${fn}() -> ${type} {\n    ${init}\n}\n`);
            attrs.push(`default = ${JSON.stringify(fn)}`);
          }
        } else if (p.optional) {
          // `x?: T` without a default is `T? = null` in Kotlin: a missing field is None
          if (!type.startsWith("Option<")) type = generic("Option", type);
          attrs.push("default");
          init = "None";
          zero = true;
        } else if (type.startsWith("Option<")) {
          // kotlinx requires a nullable property without a default; serde would take a missing Option as None
          if (!stringEnum) attrs.push('deserialize_with = "Option::deserialize"');
        } else if (p.type.kind === "Number" && type === "i32") {
          attrs.push(`deserialize_with = "${support}::deserialize_literal_i32::<_, ${p.type.value}>"`);
        }
        if (stringEnum) {
          const decoder = type.startsWith("Option<") ? "deserialize_optional_string_enum" : "deserialize_string_enum";
          attrs.push(`deserialize_with = "${support}::${decoder}"`);
        }
        return { name, type, attrs, init, zero, prop: p };
      });
  }

  function emitModel(model: Model): string {
    const fs = fields(model);
    const body = fs
      .map((f) => `${docs(f.prop, "    ")}${f.attrs.length ? `    #[serde(${f.attrs.join(", ")})]\n` : ""}    pub ${f.name}: ${f.type},\n`)
      .join("");
    // a `#{}` default of a model whose fields all default to Default::default() is a derived Default
    const derived = defaultedModels.has(model) && fs.every((f) => f.zero);
    const strict = strictJson.has(model);
    const derives = `Debug, Clone, ${derived ? "Default, " : ""}PartialEq${strict ? "" : ", Serialize, Deserialize"}`;
    const declaration = `${docs(model)}#[derive(${derives})]\npub struct ${model.name}${strict ? ` as "${model.name}"` : ""} {${body ? `\n${body}` : ""}}\n`;
    let code = strict ? `${support}::json_object! {\n${declaration.replace(/^.+/gm, "    $&")}}\n` : declaration;
    if (defaultedModels.has(model) && !derived) {
      const missing = fs.filter((f) => f.init === undefined);
      if (missing.length) unsupported(`#{} default of ${model.name}: ${missing.map((f) => f.prop.name).join(", ")} have no default`, model);
      const inits = fs.map((f) => `            ${f.name}: ${(f.init ?? "Default::default()").replaceAll("\n", "\n        ")},\n`).join("");
      code += `\nimpl Default for ${model.name} {\n    fn default() -> Self {\n        Self {\n${inits}        }\n    }\n}\n`;
    }
    return code;
  }

  function emitEnum(e: Enum): string {
    const members = [...e.members.values()].map((m) => {
      if (typeof m.value === "number") unsupported("numeric enum values", m);
      const variant = enumVariant(m.name);
      const json = String(m.value ?? m.name);
      return `${docs(m, "    ")}${variant === json ? "" : `    #[serde(rename = ${JSON.stringify(json)})]\n`}    ${variant},\n`;
    });
    return `${docs(e)}#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]\npub enum ${e.name} {\n${members.join("")}}\n`;
  }

  function emitDiscriminatedUnion(u: Union, discriminator: string, variants: Map<string, Type>): string {
    const lines = [...variants].map(([tag, type]) => {
      const variant = enumVariant(tag);
      return `${variant === tag ? "" : `    #[serde(rename = ${JSON.stringify(tag)})]\n`}    ${variant}(${rustType(type, u)}),\n`;
    });
    return `${docs(u)}#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n#[serde(tag = ${JSON.stringify(discriminator)})]\npub enum ${u.name} {\n${lines.join("")}}\n`;
  }

  function emitUnion(u: Union): string {
    const variants = [...u.variants.values()].flatMap((v) => {
      const base = v.type.kind === "Scalar" ? scalarBase(v.type) : undefined;
      if (!base || !scalars[base].variant) {
        unsupported("union variants other than string, boolean, int32, int64, float32, float64; use @discriminated for models", v);
        return [];
      }
      return [{ name: typeof v.name === "string" ? pascal(v.name) : scalars[base].variant!, base }];
    });
    variants.sort((a, b) => unionOrder.indexOf(a.base) - unionOrder.indexOf(b.base));
    const lines = variants.map((v) => `    ${v.name}(${scalars[v.base].rs}),\n`);
    return `${docs(u)}#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n#[serde(untagged)]\npub enum ${u.name} {\n${lines.join("")}}\n`;
  }

  function scalarBase(scalar: Scalar): string | undefined {
    for (let s: Scalar | undefined = scalar; s; s = s.baseScalar) if (scalars[s.name]) return s.name;
    return undefined;
  }

  // names of generated types: a bound type with the same short name is written with its full path
  const declared = new Set<string>();

  const [services, httpDiagnostics] = getAllHttpServices(program);
  program.reportDiagnostics(httpDiagnostics);

  // `model ClientJwt is BearerAuth` describes @useAuth, it is not a payload
  const isAuthScheme = (m: Model) =>
    [...m.properties.values()].some((p) => p.type.kind === "EnumMember" && p.type.enum.name === "AuthType");
  const models: Model[] = [];
  const enums: Enum[] = [];
  const unions: Union[] = [];
  const boundUnions: Union[] = [];
  (function collect(ns: Namespace) {
    // @error models are response envelopes (status code + body), not payloads
    // types bound with @rustType already exist in the application
    for (const m of ns.models.values())
      if (!isTemplateDeclaration(m) && !isErrorModel(program, m) && !boundTo(m) && !isAuthScheme(m)) models.push(m);
    for (const e of ns.enums.values()) if (!boundTo(e)) enums.push(e);
    for (const u of ns.unions.values()) if (!isTemplateDeclaration(u)) (boundTo(u) ? boundUnions : unions).push(u);
    for (const sub of ns.namespaces.values()) if (sub.name !== "TypeSpec") collect(sub);
  })(program.getGlobalNamespaceType());

  for (const u of boundUnions)
    for (const v of getDiscriminatedUnion(program, u)[0]?.variants.values() ?? [])
      if (v.kind === "Model" && !boundTo(v)) boundVariants.add(v);
  models.splice(0, models.length, ...models.filter((m) => !boundVariants.has(m)));
  for (const t of [...models, ...enums, ...unions]) declared.add(t.name!);

  const discriminated = new Map<Union, { discriminator: string; variants: Map<string, Type> }>();
  for (const u of unions) {
    const [disc] = getDiscriminatedUnion(program, u);
    if (!disc) continue;
    if (disc.options.envelope !== "none") unsupported("discriminated unions with an envelope", u);
    const discriminator = disc.options.discriminatorPropertyName;
    discriminated.set(u, { discriminator, variants: disc.variants });
    for (const type of disc.variants.values()) {
      if (type.kind !== "Model") {
        unsupported("discriminated union variants that are not models", u);
        continue;
      }
      // a bound variant is expected to leave the tag to the union, as a generated one does
      if (boundTo(type)) continue;
      const list = variantOf.get(type) ?? [];
      if (!list.includes(discriminator)) list.push(discriminator);
      variantOf.set(type, list);
    }
  }

  const outputDir = options["output-dir"] ?? ".";
  const support = options.support ?? "crate::support";
  const files: Record<string, string> = {};
  const header = "// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.\n";
  const useLines = (always: string[]) =>
    [...new Set([...always, ...used])]
      .sort()
      .map((u) => `use ${u};\n`)
      .join("");

  // models first: rustValue collects the models that need `impl Default`
  used = new Set();
  const typeDecls: [string, () => string][] = [
    ...models.map((m): [string, () => string] => [m.name, () => emitModel(m)]),
    ...enums.map((e): [string, () => string] => [e.name, () => emitEnum(e)]),
    ...unions.map((u): [string, () => string] => {
      const d = discriminated.get(u);
      return [u.name!, () => (d ? emitDiscriminatedUnion(u, d.discriminator, d.variants) : emitUnion(u))];
    }),
  ];
  // fields are typed before `impl Default` is decided: a first pass finds every `#{}` default
  for (const m of models) for (const p of props(m)) if (p.defaultValue) rustValue(p.defaultValue, p.type, p);
  defaultFns = [];
  used = new Set();
  const decls = typeDecls.map(([, emit]) => {
    defaultFns = [];
    const code = emit();
    return code + defaultFns.map((f) => `\n${f}`).join("");
  });
  const hasModels = decls.length > 0;
  if (hasModels) {
    files[`${outputDir}/models.rs`] = `${header}//! Модели запросов и ответов спеки.\n\n${useLines(["serde::Deserialize", "serde::Serialize"])}\n${decls.join("\n")}`;
  }

  // ---- <group>.rs per service interface ----

  const authContexts = options["auth-contexts"] ?? {};
  const modules: string[] = [];
  for (const service of services) {
    // TypeSpec interface, or the namespace of an operation outside one -> <group>.rs with its own routes
    const groups = new Map<string, { source: Interface | Namespace; ops: HttpOperation[] }>();
    for (const op of service.operations) {
      const source = op.operation.interface ?? op.operation.namespace!;
      const group = source.name || "Service";
      if (!groups.has(group)) groups.set(group, { source, ops: [] });
      groups.get(group)!.ops.push(op);
    }
    for (const [group, { source, ops }] of groups) {
      if (modules.includes(snake(group))) unsupported(`${group} is declared in several services`, source);
      modules.push(snake(group));
      emitGroup(group, source, ops);
    }
  }
  if (hasModels || modules.length) {
    const mods = [...(hasModels ? ["models"] : []), ...modules].map((m) => `pub mod ${m};\n`).join("");
    files[`${outputDir}/mod.rs`] = `${header}//! Код API из спеки: модели, трейты \`XxxApi\` и роутеры \`xxx_routes()\`.\n\n${mods}`;
  }

  interface Emitted {
    method: string;
    route: { path: string; verb: string; handler: string };
    decls: string[];
    resolver: boolean;
  }

  function emitGroup(group: string, source: Interface | Namespace, ops: HttpOperation[]) {
    used = new Set();
    const emitted = ops.map((op) => emitOperation(group, op));
    const api = `${group}Api`;
    const fn = `${snake(group)}_routes`;
    const resolver = emitted.some((e) => e.resolver);
    const resolverTrait = !resolver ? "" : options["auth-resolver"] ? usePath(options["auth-resolver"]) : "AuthResolver";
    // operations on one path share a MethodRouter: axum refuses the same path in two route() calls
    const paths = new Map<string, string[]>();
    for (const { route } of emitted) paths.set(route.path, [...(paths.get(route.path) ?? []), `${route.verb}(${route.handler})`]);
    const routes = [...paths].map(([path, methods]) => `\n        .route(\n            ${JSON.stringify(path)},\n            ${methods.join("\n            .")},\n        )`).join("");
    const generics = [`S: ${api}`, ...(resolver ? [`R: ${resolverTrait}`] : [])].join(", ");
    const params = ["api: Arc<S>", ...(resolver ? ["auth: Arc<R>"] : [])].join(", ");
    const verbs = [...new Set(emitted.map((e) => e.route.verb))].sort();
    const code = `${header}${docs(source).replaceAll("///", "//!") || `//! Операции \`${group}\`.\n`}
${useLines([
  "std::sync::Arc",
  "axum::Router",
  "axum::extract::Request",
  "axum::http::StatusCode",
  "axum::response::Response",
  `axum::routing::{${verbs.join(", ")}}`,
  "athletica_core::errors::AppError",
  `${support}::{self, Call}`,
  ...(hasModels ? ["super::models::*"] : []),
])}
${docs(source)}pub trait ${api}: Send + Sync + 'static {
${emitted.map((e) => e.method).join("")}}

/// Маршруты [\`${api}\`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [\`AppError\`].
pub fn ${fn}<${generics}>(${params}) -> Router {
    Router::new()${routes}
}
${emitted.flatMap((e) => e.decls).map((d) => `\n${d}`).join("")}`;
    files[`${outputDir}/${snake(group)}.rs`] = code;
  }

  // @useAuth -> auth scheme names (scheme model names); empty when the operation is anonymous
  function authSchemes(op: HttpOperation): string[] {
    const auth = getAuthenticationForOperation(program, op.operation);
    if (!auth) return [];
    const ids = auth.options.map((o) => {
      if (o.schemes.length !== 1) unsupported("several auth schemes in one @useAuth option", op.operation);
      return o.schemes[0]?.type === "noAuth" ? undefined : o.schemes[0]?.id;
    });
    if (ids.every((i) => i === undefined)) return [];
    // shortcut: no optional auth (`A | NoAuth`)
    if (ids.includes(undefined)) unsupported("optional auth (a scheme together with NoAuth)", op.operation);
    return ids.filter((i): i is string => !!i);
  }

  function emitOperation(group: string, op: HttpOperation): Emitted {
    const { operation, parameters } = op;
    const name = fieldName(operation.name, operation);
    const prefix = pascal(group) + pascal(operation.name);
    const args: string[] = [];
    const values: string[] = [];
    const reads: string[] = [];
    const decls: string[] = [];
    // path, query and header parameters: one private struct each, decoded by serde as Kotlin decodes them
    const sources = new Map<string, { struct: string; fields: string[] }>();
    let body: "none" | "json" | "multipart" = "none";
    let bodyArg = "body";
    for (const prop of operation.parameters.properties.values()) {
      const arg = fieldName(prop.name, prop);
      const http = parameters.parameters.find((x) => x.param === prop);
      if (http) {
        // a literal (e.g. contentType: "multipart/form-data") constrains the request, it carries no data
        if (prop.type.kind === "String") continue;
        if (http.type === "cookie") {
          unsupported("cookie parameters", prop);
          continue;
        }
        const type = nonNull(prop.type);
        if (type.kind !== "Enum" && type.kind !== "Scalar" && !boundTo(type)) unsupported(`${http.type} parameter of type ${type.kind}, use a scalar or enum`, prop);
        const rs = rustType(type, prop);
        // `@query x?: T = v` is never None for the implementation: a missing parameter takes the default
        const def = prop.defaultValue ? rustValue(prop.defaultValue, type, prop) : undefined;
        const optional = !!def || prop.optional || type !== prop.type;
        const source = sources.get(http.type) ?? { struct: `${prefix}${pascal(http.type)}`, fields: [] };
        sources.set(http.type, source);
        // header names are case-insensitive: HeaderMap gives them in lower case
        const attrs = [...renamed(arg, http.type === "header" ? http.name.toLowerCase() : http.name), ...(optional ? ["default"] : [])];
        source.fields.push(`${attrs.length ? `    #[serde(${attrs.join(", ")})]\n` : ""}    ${arg}: ${optional ? generic("Option", rs) : rs},\n`);
        args.push(`${arg}: ${optional && !def ? generic("Option", rs) : rs}`);
        values.push(`${http.type}.${arg}${def ? `.unwrap_or(${def})` : ""}`);
      } else if (parameters.body?.property === prop) {
        bodyArg = arg;
        if (parameters.body.bodyKind === "multipart") {
          // multipart is left to the implementation: it reads the fields itself
          body = "multipart";
          args.push(`${arg}: ${usePath("axum::extract::Multipart")}`);
        } else {
          body = "json";
          args.push(`${arg}: ${rustType(prop.type, prop)}`);
        }
        values.push(arg);
      } else {
        unsupported("implicit request body, mark the parameter with @body", prop);
      }
    }
    for (const [kind, { struct, fields }] of sources) {
      decls.push(`#[derive(serde::Deserialize)]\nstruct ${struct} {\n${fields.join("")}}\n`);
      const read = kind === "path" ? `${kind}(&mut call).await?` : `${kind}(&call)?`;
      reads.push(`let ${kind}: ${struct} = support::${read};`);
    }
    if (body !== "none") reads.push(`let ${bodyArg} = support::${body}(&call, body).await?;`);

    // error responses are produced by the implementation (AppError), not by the signature
    const ok = op.responses.filter((r) => !isErrorModel(program, r.type));
    if (ok.length > 1) unsupported("several success responses", operation);
    // `void` gets its status from the options; a declared @statusCode is taken as is
    const isVoid = !ok[0] || (ok[0].type.kind === "Intrinsic" && ok[0].type.name === "void");
    const code = isVoid ? (options["void-status"] ?? 204) : typeof ok[0].statusCodes === "number" ? ok[0].statusCodes : 200;
    const status = `StatusCode::from_u16(${code}).unwrap_or(StatusCode::OK)`;
    const statusExpr = { 200: "StatusCode::OK", 201: "StatusCode::CREATED", 202: "StatusCode::ACCEPTED", 204: "StatusCode::NO_CONTENT" }[code] ?? status;
    const responseBody = ok[0]?.responses[0]?.body;
    let ret = "()";
    let respond: string;
    if (!responseBody) {
      respond = options["void-body"] === "unit" ? `support::unit_response(call, ${statusExpr})` : `support::empty_response(call, ${statusExpr})`;
    } else if (responseBody.bodyKind !== "single") {
      unsupported(`${responseBody.bodyKind} response body`, operation);
      respond = `support::empty_response(call, ${statusExpr})`;
    } else {
      ret = rustType(responseBody.type, operation);
      if (ret === "Vec<u8>") {
        // several content types (CSV or XLSX): the implementation sets Content-Type in call.response_headers
        const contentType = responseBody.contentTypes.length === 1 ? `Some(${JSON.stringify(responseBody.contentTypes[0])})` : "None";
        respond = `support::bytes_response(call, ${statusExpr}, ${contentType}, result)`;
      } else if (ret === "String" && responseBody.contentTypes.every((c) => c.startsWith("text/"))) {
        respond = `support::text_response(call, ${statusExpr}, result)`;
      } else {
        respond = `support::json_response(call, ${statusExpr}, &result)`;
      }
    }

    const schemes = authSchemes(op);
    if (schemes.length > 1) unsupported("several auth schemes for one operation", operation);
    const scheme = schemes[0];
    let ctx: AuthContext | undefined;
    if (scheme) {
      ctx = authContexts[scheme];
      if (!ctx) unsupported(`auth scheme ${scheme} without an auth-contexts entry`, operation);
    }
    const ctxType = ctx ? usePath(ctx.context) : undefined;
    const methodArgs = ["&self", "call: &mut Call", ...(ctxType ? [`ctx: ${ctxType}`] : []), ...args];
    const method = `${docs(operation, "    ")}    fn ${name}(${methodArgs.join(", ")}) -> impl Future<Output = Result<${ret}, AppError>> + Send;\n`;

    // the context is resolved before the request is read: a blocked or revoked session answers 401, not 400
    const lines = [
      `let (mut call, ${body === "none" ? "_" : "body"}) = Call::new(request);`,
      ...(ctx ? [`let ctx = auth.${ctx.resolve}(&call.request).await?;`] : []),
      ...reads,
      `${ret === "()" ? "" : "let result = "}api.${name}(${["&mut call", ...(ctx ? ["ctx"] : []), ...values].join(", ")}).await?;`,
      `Ok::<Response, AppError>(${respond})`,
    ];
    const clones = ctx ? "let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));" : "let api = Arc::clone(&api);";
    const handler = `{\n                ${clones}\n                move |request: Request| async move {\n${lines.map((l) => `                    ${l}\n`).join("")}                }\n            }`;
    return { method, route: { path: op.path, verb: op.verb, handler }, decls, resolver: !!ctx };
  }

  if (program.compilerOptions.noEmit) return;
  for (const [path, content] of Object.entries(files)) {
    await emitFile(program, { path: resolvePath(context.emitterOutputDir, path), content });
  }
}
