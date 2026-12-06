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

export interface KtorEmitterOptions {
  package?: string; // root package; models go to <package>.models
  "models-dir"?: string; // relative to the emitter output dir, or absolute
  "server-dir"?: string;
  // auth scheme (model name in @useAuth) -> Kotlin context type its operations run in, built by the application
  "auth-contexts"?: Record<string, string>;
  "void-status"?: number; // status of a `void` response; an explicit @statusCode in the spec wins
  "void-body"?: "none" | "unit"; // "unit" responds `Unit`, which ContentNegotiation sends as `{}`
}

export const $lib = createTypeSpecLibrary({
  name: "typespec-ktor-emitter",
  diagnostics: {
    unsupported: {
      severity: "error",
      messages: { default: paramMessage`Not supported by the ktor emitter yet: ${"what"}` },
    },
  },
  emitter: {
    options: {
      type: "object",
      additionalProperties: false,
      properties: {
        package: { type: "string", nullable: true },
        "models-dir": { type: "string", nullable: true },
        "server-dir": { type: "string", nullable: true },
        "auth-contexts": { type: "object", additionalProperties: { type: "string" }, required: [], nullable: true },
        "void-status": { type: "integer", nullable: true },
        "void-body": { type: "string", enum: ["none", "unit"], nullable: true },
      },
    } as JSONSchemaType<KtorEmitterOptions>,
  },
});

const kotlinTypeKey = $lib.createStateSymbol("kotlinType");

// not exported as `$kotlinType`: an exported `$` function would also register as a global decorator
function kotlinTypeDecorator(context: DecoratorContext, target: Scalar | Model | Enum | Union, fqn: string) {
  context.program.stateMap(kotlinTypeKey).set(target, fqn);
}

/** @internal */
export const $decorators = { "TypeSpec.Ktor": { kotlinType: kotlinTypeDecorator } };

// TypeSpec scalar -> Kotlin type, String->T? parser for query/path/header, primitive-union support.
interface ScalarInfo {
  kt: string;
  import?: string;
  parse?: string;
  variant?: string; // set for scalars allowed in primitive unions
  encode?: string;
  json?: string; // JsonPrimitive accessor; absent for string (checked via isString)
}
const parsed = (type: string) => `{ runCatching { ${type}.parse(it) }.getOrNull() }`;
const scalars: Record<string, ScalarInfo> = {
  string: { kt: "String", parse: "{ it }", variant: "Str", encode: "encodeString" },
  boolean: { kt: "Boolean", parse: "String::toBooleanStrictOrNull", variant: "Bool", encode: "encodeBoolean", json: "booleanOrNull" },
  int32: { kt: "Int", parse: "String::toIntOrNull", variant: "Int32", encode: "encodeInt", json: "intOrNull" },
  int64: { kt: "Long", parse: "String::toLongOrNull", variant: "Int64", encode: "encodeLong", json: "longOrNull" },
  float32: { kt: "Float", parse: "String::toFloatOrNull", variant: "Float32", encode: "encodeFloat", json: "floatOrNull" },
  float64: { kt: "Double", parse: "String::toDoubleOrNull", variant: "Float64", encode: "encodeDouble", json: "doubleOrNull" },
  plainDate: { kt: "LocalDate", import: "kotlinx.datetime.LocalDate", parse: parsed("LocalDate") },
  plainTime: { kt: "LocalTime", import: "kotlinx.datetime.LocalTime", parse: parsed("LocalTime") },
  // shortcut: offsetDateTime maps to Instant and drops the offset, as the Athletica contracts do
  offsetDateTime: { kt: "Instant", import: "kotlin.time.Instant", parse: parsed("Instant") },
  utcDateTime: { kt: "Instant", import: "kotlin.time.Instant", parse: parsed("Instant") },
  bytes: { kt: "ByteArray" },
};
// union deserialization tries narrower types first, so 1 decodes as Int32 rather than Float64
const unionOrder = ["boolean", "int32", "int64", "float32", "float64"];

const keywords = new Set(
  "as break class continue do else false for fun if in interface is null object package return super this throw true try typealias typeof val var when while".split(" "),
);
const id = (name: string) => (keywords.has(name) || !/^[A-Za-z_][A-Za-z0-9_]*$/.test(name) ? `\`${name}\`` : name);
const capitalize = (s: string) => s[0].toUpperCase() + s.slice(1);
const statusNames: Record<number, string> = { 200: "OK", 201: "Created", 202: "Accepted", 204: "NoContent" };
const status = (code: number) => `HttpStatusCode.${statusNames[code] ?? `fromValue(${code})`}`;


export async function $onEmit(context: EmitContext<KtorEmitterOptions>) {
  const { program, options } = context;
  const unsupported = (what: string, target: DiagnosticTarget) =>
    $lib.reportDiagnostic(program, { code: "unsupported", format: { what }, target });

  // imports needed by the file currently being generated; reset before each file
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

  const boundTo = (type: Type): string | undefined => program.stateMap(kotlinTypeKey).get(type);

  // KDoc from the spec's doc comments / @doc
  function kdoc(type: Type, indent = ""): string {
    const doc = getDoc(program, type)?.replaceAll("*/", "*\\/");
    if (!doc) return "";
    const lines = doc.split("\n");
    if (lines.length === 1) return `${indent}/** ${doc} */\n`;
    return `${indent}/**\n${lines.map((l) => `${indent} *${l ? ` ${l}` : ""}\n`).join("")}${indent} */\n`;
  }

  function kotlinType(type: Type, target: DiagnosticTarget): string {
    const fqn = boundTo(type);
    if (fqn) {
      if (fqn.includes(".")) used.add(fqn);
      return id(fqn.split(".").pop()!);
    }
    switch (type.kind) {
      case "Scalar": {
        const info = scalarInfo(type);
        if (info) {
          if (info.import) used.add(info.import);
          return info.kt;
        }
        unsupported(`scalar ${type.name}`, target);
        return "Any";
      }
      case "Model":
        if (boundVariants.has(type)) {
          unsupported(`direct reference to ${type.name}, a variant of a @kotlinType union; bind it with @kotlinType too`, target);
          return "Any";
        }
        if (isArrayModelType(type)) return `List<${kotlinType(type.indexer.value, target)}>`;
        if (isRecordModelType(type)) return `Map<String, ${kotlinType(type.indexer.value, target)}>`;
        if (type.name) return id(type.name);
        unsupported("anonymous model, declare a named model", target);
        return "Any";
      case "Enum":
        return id(type.name);
      case "Union": {
        if (type.name) return id(type.name);
        const inner = nonNull(type);
        // `T | null` is the only anonymous union we can express without a named sealed interface
        if (inner !== type && type.variants.size === 2) return `${kotlinType(inner, target)}?`;
        unsupported("anonymous union, declare a named union", target);
        return "Any";
      }
      case "String":
        return "String";
      case "Number":
        return Number.isInteger(type.value) ? "Int" : "Double";
      case "Boolean":
        return "Boolean";
      case "Intrinsic":
        if (type.name === "unknown") {
          used.add("kotlinx.serialization.json.JsonElement");
          return "JsonElement";
        }
      // fallthrough
      default:
        unsupported(`type kind ${type.kind}`, target);
        return "Any";
    }
  }

  // Kotlin expression for a spec value (a field default) of the given type
  function kotlinValue(value: Value, type: Type, target: DiagnosticTarget): string {
    const t = nonNull(type);
    switch (value.valueKind) {
      case "NullValue":
        return "null";
      case "BooleanValue":
        return String(value.value);
      case "StringValue":
        return JSON.stringify(value.value).replaceAll("$", "\\$");
      case "NumericValue": {
        const n = value.value.toString();
        const kt = kotlinType(t, target);
        const literal = kt === "Long" ? `${n}L` : kt === "Float" ? `${n}f` : kt === "Double" && !n.includes(".") ? `${n}.0` : n;
        // a bound scalar (value class with an invariant) is built by its smart constructor
        return t.kind === "Scalar" && boundTo(t) ? `${kt}.from(${n})` : literal;
      }
      case "EnumValue":
        return `${kotlinType(t, target)}.${id(value.value.name)}`;
      case "ArrayValue": {
        const element = t.kind === "Model" && isArrayModelType(t) ? t.indexer.value : t;
        const items = value.values.map((v) => kotlinValue(v, element, target));
        return items.length ? `listOf(${items.join(", ")})` : "emptyList()";
      }
      case "ObjectValue":
        if (t.kind === "Model" && isRecordModelType(t)) {
          if (value.properties.size) unsupported("non-empty record default", target);
          return "emptyMap()";
        }
        // shortcut: object defaults only as `#{}`, i.e. the model with all its own defaults
        if (value.properties.size) unsupported("non-empty object default, use #{}", target);
        return `${kotlinType(t, target)}()`;
      default:
        unsupported(`default value of kind ${value.valueKind}`, target);
        return "null";
    }
  }

  // ---- models/<Name>.kt ----

  function props(model: Model): ModelProperty[] {
    // shortcut: base model properties are flattened into the data class, no Kotlin inheritance
    return [...(model.baseModel ? props(model.baseModel) : []), ...model.properties.values()];
  }

  // model -> discriminated unions it is a variant of; kotlinx writes the discriminator itself
  const variantOf = new Map<Model, { union: string; tag: string; discriminator: string }[]>();
  // variants of a @kotlinType union exist in the application together with the union
  const boundVariants = new Set<Model>();

  function emitModel(model: Model): string {
    const parents = variantOf.get(model) ?? [];
    const fields = props(model)
      .filter((p) => !parents.some((u) => u.discriminator === p.name))
      .map((p) => {
        let type = kotlinType(p.type, p);
        // `x?: T = v` is a field with a default: non-null in Kotlin; `x?: T` without one defaults to null
        const def = p.defaultValue ? kotlinValue(p.defaultValue, p.type, p) : undefined;
        if (p.optional && !def && !type.endsWith("?")) type += "?";
        const init = def ? ` = ${def}` : p.optional ? " = null" : "";
        return `${kdoc(p, "    ")}    @SerialName("${p.name}")\n    val ${id(p.name)}: ${type}${init},\n`;
      });
    // shortcut: a model in several discriminated unions takes the tag of the first one
    const tag = parents.length ? `@SerialName("${parents[0].tag}")\n` : "";
    const supers = parents.length ? ` : ${parents.map((u) => id(u.union)).join(", ")}` : "";
    // data classes need at least one field; a variant carrying only its discriminator becomes an object
    const decl = fields.length ? `data class ${id(model.name)}(\n${fields.join("")})` : `data object ${id(model.name)}`;
    return `${kdoc(model)}@Serializable\n${tag}${decl}${supers}\n`;
  }

  function emitEnum(e: Enum): string {
    const members = [...e.members.values()].map((m) => {
      if (typeof m.value === "number") unsupported("numeric enum values", m);
      return `${kdoc(m, "    ")}    @SerialName("${m.value ?? m.name}")\n    ${id(m.name)},\n`;
    });
    return `${kdoc(e)}@Serializable\nenum class ${id(e.name)} {\n${members.join("")}}\n`;
  }

  function emitDiscriminatedUnion(u: Union, discriminator: string): string {
    used.add("kotlinx.serialization.json.JsonClassDiscriminator");
    return `${kdoc(u)}@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonClassDiscriminator("${discriminator}")
sealed interface ${id(u.name!)}
`;
  }

  function emitUnion(u: Union): string {
    const name = id(u.name!);
    for (const imp of ["descriptors.*", "encoding.*", "json.*"]) used.add(`kotlinx.serialization.${imp}`);
    used.add("kotlin.jvm.JvmInline"); // not a default import outside JVM (KMP commonMain)
    const variants = [...u.variants.values()].flatMap((v) => {
      const info = v.type.kind === "Scalar" ? scalarInfo(v.type) : undefined;
      if (!info?.encode) {
        unsupported("union variants other than string, boolean, int32, int64, float32, float64; use @discriminated for models", v);
        return [];
      }
      return [{ cls: typeof v.name === "string" ? capitalize(v.name) : info.variant!, info }];
    });
    const str = variants.find((v) => !v.info.json);
    const rank = (info: ScalarInfo) => unionOrder.findIndex((k) => scalars[k] === info);
    const others = variants.filter((v) => v.info.json).sort((a, b) => rank(a.info) - rank(b.info));
    return `${kdoc(u)}@Serializable(with = ${name}Serializer::class)
sealed interface ${name} {
${variants.map((v) => `    @JvmInline value class ${v.cls}(val value: ${v.info.kt}) : ${name}\n`).join("")}}

object ${name}Serializer : KSerializer<${name}> {
    // shortcut: descriptor is a dummy STRING, works for JSON only
    override val descriptor = PrimitiveSerialDescriptor("${u.name}", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: ${name}) = when (value) {
${variants.map((v) => `        is ${name}.${v.cls} -> encoder.${v.info.encode}(value.value)\n`).join("")}    }

    override fun deserialize(decoder: Decoder): ${name} {
        val json = decoder as? JsonDecoder ?: throw SerializationException("${u.name}: only JSON supported")
        val p = json.decodeJsonElement() as? JsonPrimitive
            ?: throw SerializationException("${u.name}: expected a primitive")
        if (p.isString) ${str ? `return ${name}.${str.cls}(p.content)` : `throw SerializationException("${u.name}: unexpected string")`}
${others.map((v) => `        p.${v.info.json}?.let { return ${name}.${v.cls}(it) }\n`).join("")}        throw SerializationException("${u.name}: unexpected value $p")
    }
}
`;
  }

  const [services, httpDiagnostics] = getAllHttpServices(program);
  program.reportDiagnostics(httpDiagnostics);

  const rootPkg = options.package ?? "";
  const modelsPkg = rootPkg ? `${rootPkg}.models` : "models";
  const pkgLine = (pkg: string) => (pkg ? `package ${pkg}\n\n` : "");
  const importLines = (always: string[]) =>
    [...new Set([...always, ...used])]
      .sort()
      .map((i) => `import ${i}\n`)
      .join("");

  // `model ClientJwt is BearerAuth` describes @useAuth, it is not a payload
  const isAuthScheme = (m: Model) =>
    [...m.properties.values()].some((p) => p.type.kind === "EnumMember" && p.type.enum.name === "AuthType");
  const models: Model[] = [];
  const enums: Enum[] = [];
  const unions: Union[] = [];
  const boundUnions: Union[] = [];
  (function collect(ns: Namespace) {
    // @error models are response envelopes (status code + body), not payloads
    // types bound with @kotlinType already exist in the application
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

  const discriminators = new Map<Union, string>();
  for (const u of unions) {
    const [disc] = getDiscriminatedUnion(program, u);
    if (!disc) continue;
    if (disc.options.envelope !== "none") unsupported("discriminated unions with an envelope", u);
    discriminators.set(u, disc.options.discriminatorPropertyName);
    for (const [tag, type] of disc.variants) {
      if (type.kind !== "Model") {
        unsupported("discriminated union variants that are not models", u);
        continue;
      }
      // shortcut: a bound model cannot be made to implement the sealed interface, it is left out of the hierarchy
      if (boundTo(type)) continue;
      const list = variantOf.get(type) ?? [];
      list.push({ union: u.name!, tag, discriminator: disc.options.discriminatorPropertyName });
      variantOf.set(type, list);
    }
  }

  const modelsDir = options["models-dir"] ?? "models";
  const serverDir = options["server-dir"] ?? ".";
  const files: Record<string, string> = {};
  const emitTo = <T extends { name?: string | symbol }>(type: T, emit: (t: T) => string) => {
    used = new Set();
    const code = emit(type);
    files[`${modelsDir}/${String(type.name)}.kt`] = `${pkgLine(modelsPkg)}${importLines(["kotlinx.serialization.*"])}\n${code}`;
  };
  for (const m of models) emitTo(m, emitModel);
  for (const e of enums) emitTo(e, emitEnum);
  for (const u of unions) {
    const d = discriminators.get(u);
    emitTo(u, d ? (x) => emitDiscriminatedUnion(x, d) : emitUnion);
  }
  const modelsImport = Object.keys(files).length ? [`${modelsPkg}.*`] : [];

  // ---- <Service>Api.kt + <Service>Routes.kt per service ----

  const sources = {
    // pathParameters, not parameters: the latter puts query values first, so ?id= would override the path
    path: (n: string) => `call.pathParameters["${n}"]`,
    query: (n: string) => `call.request.queryParameters["${n}"]`,
    header: (n: string) => `call.request.headers["${n}"]`,
    cookie: (n: string) => `call.request.cookies["${n}"]`,
  };
  const lowerFirst = (s: string) => s[0].toLowerCase() + s.slice(1);

  const authContexts = options["auth-contexts"] ?? {};
  for (const service of services) {
    // TypeSpec interface, or the namespace of an operation outside one -> <Name>Api.kt with its own routes
    const groups = new Map<string, { source: Interface | Namespace; ops: HttpOperation[] }>();
    for (const op of service.operations) {
      const source = op.operation.interface ?? op.operation.namespace!;
      const group = source.name || "Service";
      if (!groups.has(group)) groups.set(group, { source, ops: [] });
      groups.get(group)!.ops.push(op);
    }
    for (const [group, { source, ops }] of groups) {
      if (files[`${serverDir}/${group}Api.kt`]) unsupported(`${group} is declared in several services`, source);
      emitGroup(group, source, ops);
    }
  }
  if (Object.keys(files).some((f) => f.endsWith("Api.kt"))) {
    used = new Set();
    files[`${serverDir}/RouteParams.kt`] = `${pkgLine(rootPkg)}${importLines(["io.ktor.server.plugins.*", "kotlinx.serialization.json.*"])}
internal fun <T : Any> param(name: String, raw: String?, parse: (String) -> T?): T =
    optParam(name, raw ?: throw BadRequestException("Missing parameter $name"), parse)!!

internal fun <T : Any> optParam(name: String, raw: String?, parse: (String) -> T?): T? =
    raw?.let { parse(it) ?: throw BadRequestException("Invalid parameter $name") }

// enum and @kotlinType query/path/header values go through the type's serializer, as in JSON
internal inline fun <reified T> decodeJson(raw: String): T? =
    runCatching { Json.decodeFromJsonElement<T>(JsonPrimitive(raw)) }.getOrNull()
`;
  }

  function emitGroup(group: string, source: Interface | Namespace, ops: HttpOperation[]) {
    used = new Set();
    const methods: string[] = [];
    const routes: string[] = [];
    // auth scheme -> context type, each becomes a `suspend (RoutingCall) -> T` parameter of the routes function
    const contexts = new Map<string, string>();
    for (const op of ops) emitOperation(op, methods, routes, contexts);
    const api = `${id(group)}Api`;
    const contextParams = [...contexts].map(([scheme, kt]) => `, ${id(lowerFirst(scheme))}: suspend (RoutingCall) -> ${kt}`);
    files[`${serverDir}/${group}Api.kt`] = `${pkgLine(rootPkg)}${importLines([
      ...modelsImport,
      "io.ktor.http.*",
      ...(routes.some((r) => r.startsWith("    authenticate(")) ? ["io.ktor.server.auth.*"] : []),
      "io.ktor.server.request.*",
      "io.ktor.server.response.*",
      "io.ktor.server.routing.*",
    ])}
${kdoc(source)}interface ${api} {
${methods.join("")}}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.${id(lowerFirst(group))}Routes(api: ${api}${contextParams.join("")}) {
${routes.join("")}}
`;
  }

  // @useAuth -> Ktor auth provider names (scheme model names); empty when the operation is anonymous
  function authProviders(op: HttpOperation): string[] {
    const auth = getAuthenticationForOperation(program, op.operation);
    if (!auth) return [];
    const ids = auth.options.map((o) => {
      if (o.schemes.length !== 1) unsupported("several auth schemes in one @useAuth option", op.operation);
      return o.schemes[0]?.type === "noAuth" ? undefined : o.schemes[0]?.id;
    });
    if (ids.every((i) => i === undefined)) return [];
    // shortcut: no optional auth (`A | NoAuth`); add authenticate(optional = true) when the spec needs it
    if (ids.includes(undefined)) unsupported("optional auth (a scheme together with NoAuth)", op.operation);
    return ids.filter((i): i is string => !!i);
  }

  function emitOperation(
    op: HttpOperation,
    methods: string[],
    routes: string[],
    contexts: Map<string, string>,
  ) {
    const { operation, parameters } = op;
    const name = id(operation.name);
    const args: string[] = [];
    const reads: string[] = [];
    for (const prop of operation.parameters.properties.values()) {
      const p = id(prop.name);
      const http = parameters.parameters.find((x) => x.param === prop);
      if (http) {
        // a literal (e.g. contentType: "multipart/form-data") constrains the request, it carries no data
        if (prop.type.kind === "String") continue;
        const type = nonNull(prop.type);
        // `@query x?: T = v` is never null for the implementation: a missing parameter takes the default
        const def = prop.defaultValue ? kotlinValue(prop.defaultValue, prop.type, prop) : undefined;
        const optional = !def && (prop.optional || type !== prop.type);
        let kt: string | undefined;
        let parse: string | undefined;
        if (type.kind === "Enum" || boundTo(type)) {
          kt = kotlinType(type, prop);
          parse = `{ decodeJson<${kt}>(it) }`;
        } else if (type.kind === "Scalar") {
          kt = kotlinType(type, prop);
          parse = scalarInfo(type)?.parse;
        }
        if (!parse) unsupported(`${http.type} parameter of type ${type.kind}, use a scalar or enum`, prop);
        args.push(`${p}: ${kt ?? "Any"}${optional ? "?" : ""}`);
        const read = `${optional || def ? "optParam" : "param"}("${http.name}", ${sources[http.type](http.name)}, ${parse ?? "{ it }"})`;
        reads.push(`val ${p} = ${read}${def ? ` ?: ${def}` : ""}`);
      } else if (parameters.body?.property === prop) {
        // multipart is left to the implementation: it reads call.receiveMultipart() itself
        if (parameters.body.bodyKind === "multipart") continue;
        const type = kotlinType(prop.type, prop);
        args.push(`${p}: ${type}`);
        reads.push(`val ${p} = call.receive<${type}>()`);
      } else {
        unsupported("implicit request body, mark the parameter with @body", prop);
      }
    }

    // error responses are produced by the implementation (exceptions + StatusPages), not by the signature
    const ok = op.responses.filter((r) => !isErrorModel(program, r.type));
    if (ok.length > 1) unsupported("several success responses", operation);
    // `void` gets its status from the options; a declared @statusCode is taken as is
    const isVoid = !ok[0] || (ok[0].type.kind === "Intrinsic" && ok[0].type.name === "void");
    const code = isVoid ? (options["void-status"] ?? 204) : typeof ok[0].statusCodes === "number" ? ok[0].statusCodes : 200;
    const body = ok[0]?.responses[0]?.body;
    let ret = "";
    let respond: string[];
    if (!body) {
      respond = [options["void-body"] === "unit" ? `call.respond(${status(code)}, Unit)` : `call.respond(${status(code)})`];
    } else if (body.bodyKind !== "single") {
      unsupported(`${body.bodyKind} response body`, operation);
      respond = [];
    } else {
      ret = kotlinType(body.type, operation);
      // several content types (CSV or XLSX): the implementation picks one and sets the Content-Type header itself
      const bytesType = body.contentTypes.length === 1 ? `ContentType.parse("${body.contentTypes[0]}"), ` : "status = ";
      respond =
        ret === "ByteArray"
          ? [`call.respondBytes(result, ${bytesType}${status(code)})`]
          : [code === 200 ? "call.respond(result)" : `call.respond(${status(code)}, result)`];
    }

    const providers = authProviders(op);
    const contextTypes = providers.flatMap((p) => (authContexts[p] ? [[p, authContexts[p]]] : []));
    // the context is built from the scheme's principal, so it is only known when that scheme is the only one
    if (contextTypes.length && providers.length > 1) unsupported("several auth schemes with a context type", operation);
    const [scheme, contextFqn] = contextTypes[0] ?? [];
    let contextType: string | undefined;
    if (scheme && contextFqn) {
      used.add(contextFqn);
      contextType = id(contextFqn.split(".").pop()!);
      contexts.set(scheme, contextType);
    }
    methods.push(
      `${kdoc(operation, "    ")}${contextType ? `    context(ctx: ${contextType})\n` : ""}    suspend fun ${name}(${["call: RoutingCall", ...args].join(", ")})${ret ? `: ${ret}` : ""}\n`,
    );

    const invoke = `api.${name}(${["call", ...args.map((a) => a.split(":")[0])].join(", ")})`;
    // the context is built before the request is read: a blocked or revoked session answers 401, not 400
    const withContext = !!(scheme && contextType);
    const call = withContext ? `context(authContext) { ${invoke} }` : invoke;
    const lines = [
      ...(withContext ? [`val authContext = ${id(lowerFirst(scheme!))}(call)`] : []),
      ...reads,
      ret ? `val result = ${call}` : call,
      ...respond,
    ];
    const indent = providers.length ? "    " : "";
    const route = `    ${indent}${op.verb}("${op.path}") {\n${lines.map((l) => `        ${indent}${l}\n`).join("")}    ${indent}}\n`;
    routes.push(providers.length ? `    authenticate(${providers.map((p) => `"${p}"`).join(", ")}) {\n${route}    }\n` : route);
  }

  if (program.compilerOptions.noEmit) return;
  for (const [path, content] of Object.entries(files)) {
    await emitFile(program, { path: resolvePath(context.emitterOutputDir, path), content });
  }
}
