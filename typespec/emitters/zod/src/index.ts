import {
  createTypeSpecLibrary,
  emitFile,
  getDiscriminatedUnion,
  getFormat,
  getMaxLength,
  getMaxValue,
  getMinLength,
  getMinValue,
  getPattern,
  isArrayModelType,
  isNullType,
  isRecordModelType,
  paramMessage,
  resolvePath,
  type DiagnosticTarget,
  type EmitContext,
  type Enum,
  type JSONSchemaType,
  type Model,
  type ModelProperty,
  type Scalar,
  type Type,
  type Union,
} from "@typespec/compiler";
import { getAllHttpServices, type HttpOperation, type HttpOperationMultipartBody } from "@typespec/http";

export interface ZodEmitterOptions {
  // namespace name of an operation (or of its interface) -> output file; unset: everything goes to contracts.ts
  files?: Record<string, string>;
  // stripped from operation paths for the keys of `endpoints`
  "path-prefix"?: string;
  // first lines of every file, e.g. "generated, do not edit"
  header?: string[];
}

export const $lib = createTypeSpecLibrary({
  name: "typespec-zod-emitter",
  diagnostics: {
    unsupported: {
      severity: "error",
      messages: { default: paramMessage`Not supported by the zod emitter yet: ${"what"}` },
    },
    unmapped: {
      severity: "error",
      messages: { default: paramMessage`Operations of namespace ${"ns"} have no file in the "files" option` },
    },
  },
  emitter: {
    options: {
      type: "object",
      additionalProperties: false,
      properties: {
        files: { type: "object", additionalProperties: { type: "string" }, required: [], nullable: true },
        "path-prefix": { type: "string", nullable: true },
        header: { type: "array", items: { type: "string" }, nullable: true },
      },
    } as JSONSchemaType<ZodEmitterOptions>,
  },
});

// Request: a field with a default (`x?: T`) may be omitted. Response: the server always sends it.
type Role = "request" | "response";

type Expr =
  | { kind: "inline"; zod: string }
  | { kind: "ref"; def: Def }
  | { kind: "nullable"; inner: Expr }
  | { kind: "array"; element: Expr }
  | { kind: "record"; key?: string; value: Expr }
  | { kind: "object"; fields: Field[] };

interface Field {
  name: string;
  type: Expr;
  optional: boolean;
}

type Def =
  | { kind: "scalar"; name: string; zod: string }
  | { kind: "enum"; name: string; values: string[] }
  | { kind: "object"; name: string; fields: Field[] }
  | { kind: "union"; name: string; discriminator: string; variants: Def[] };

const stdScalars: Record<string, string> = {
  string: "z.string()",
  boolean: "z.boolean()",
  int8: "z.int32()",
  int16: "z.int32()",
  int32: "z.int32()",
  int64: "z.int()",
  uint32: "z.uint32()",
  integer: "z.int()",
  float32: "z.number()",
  float64: "z.number()",
  plainDate: "z.iso.date()",
  plainTime: "z.iso.time()",
  plainDateTime: "z.iso.datetime({ local: true })",
  offsetDateTime: "z.iso.datetime({ offset: true })",
  utcDateTime: "z.iso.datetime({ offset: true })",
};
const temporal = new Set(["plainDate", "plainTime", "plainDateTime", "offsetDateTime", "utcDateTime"]);
const recordKey = Symbol.for("TypeSpec.Contract.recordKey");

const literal = (value: string) => JSON.stringify(value);
const property = (name: string) => (/^[A-Za-z_$][A-Za-z0-9_$]*$/.test(name) ? name : literal(name));

function refs(expr: Expr): Def[] {
  switch (expr.kind) {
    case "inline":
      return [];
    case "ref":
      return [expr.def];
    case "nullable":
      return refs(expr.inner);
    case "array":
      return refs(expr.element);
    case "record":
      return refs(expr.value);
    case "object":
      return expr.fields.flatMap((f) => refs(f.type));
  }
}

function dependencies(def: Def): Def[] {
  switch (def.kind) {
    case "scalar":
    case "enum":
      return [];
    case "object":
      return def.fields.flatMap((f) => refs(f.type));
    case "union":
      return def.variants;
  }
}

interface Endpoint {
  path: string;
  method: string;
  input: "none" | "body" | "query" | "multipart";
  request?: Expr;
  output: "empty" | "json" | "file";
  response?: Expr;
}

export async function $onEmit(context: EmitContext<ZodEmitterOptions>) {
  const { program, options } = context;
  const unsupported = (what: string, target: DiagnosticTarget) =>
    $lib.reportDiagnostic(program, { code: "unsupported", format: { what }, target });

  // ---- spec types -> definitions (shared by all files; each file prints what its endpoints reach) ----

  const defs = new Map<Type, Def>();

  // A scalar of the spec is a nominal type, a branded schema of its own, unless it only constrains
  // a value (length, range) or only puts a format on a standard scalar (`Uuid`): those are inlined.
  function scalarExpr(scalar: Scalar): Expr {
    if (isStd(scalar)) {
      if (stdScalars[scalar.name]) return { kind: "inline", zod: stdScalars[scalar.name] };
      unsupported(`scalar ${scalar.name}`, scalar);
      return { kind: "inline", zod: "z.unknown()" };
    }
    const base = scalar.baseScalar;
    if (!base) {
      unsupported(`scalar ${scalar.name}`, scalar);
      return { kind: "inline", zod: "z.unknown()" };
    }
    const baseExpr = scalarExpr(base);
    let zod = baseExpr.kind === "ref" && baseExpr.def.kind === "scalar" ? unbranded(baseExpr.def.zod) : inlineZod(baseExpr);
    const format = getFormat(program, scalar);
    if (format === "uuid") zod = "z.uuid()";
    else if (format) unsupported(`format ${format}`, scalar);
    const pattern = getPattern(program, scalar);
    if (pattern) zod += `.regex(/${pattern.replaceAll("/", "\\/")}/)`;
    const bounds = [getMinLength(program, scalar), getMaxLength(program, scalar), getMinValue(program, scalar), getMaxValue(program, scalar)];
    const [minLength, maxLength, minValue, maxValue] = bounds;
    for (const [method, value] of [["min", minLength ?? minValue], ["max", maxLength ?? maxValue]] as const)
      if (value !== undefined) zod += `.${method}(${value})`;
    const constraint = bounds.some((b) => b !== undefined);
    const formatOnly = !pattern && isStd(base) && !temporal.has(base.name);
    if (constraint || formatOnly) return { kind: "inline", zod };
    return ref(scalar, () => ({ kind: "scalar", name: scalar.name, zod: `${zod}.brand<${literal(scalar.name)}>()` }));
  }

  const isStd = (scalar: Scalar) => scalar.namespace?.name === "TypeSpec";
  const unbranded = (zod: string) => zod.replace(/\.brand<"[^"]*">\(\)$/, "");
  const inlineZod = (expr: Expr) => (expr.kind === "inline" ? expr.zod : "z.unknown()");

  function ref(type: Type, build: () => Def): Expr {
    let def = defs.get(type);
    if (!def) {
      def = build();
      defs.set(type, def);
    }
    return { kind: "ref", def };
  }

  function props(model: Model): ModelProperty[] {
    return [...(model.baseModel ? props(model.baseModel) : []), ...model.properties.values()];
  }


  function unionDef(union: Union): Def {
    const [disc] = getDiscriminatedUnion(program, union);
    if (!disc) {
      unsupported("unions without @discriminated", union);
      return { kind: "scalar", name: union.name!, zod: "z.unknown()" };
    }
    if (disc.options.envelope !== "none") unsupported("discriminated unions with an envelope", union);
    const discriminator = disc.options.discriminatorPropertyName;
    const def: Def = { kind: "union", name: union.name!, discriminator, variants: [] };
    defs.set(union, def);
    def.variants = [...disc.variants.entries()]
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .flatMap(([, type]) => {
        if (type.kind !== "Model") {
          unsupported("discriminated union variants that are not models", union);
          return [];
        }
        const variant = expr(type, union);
        return variant.kind === "ref" ? [variant.def] : [];
      });
    return def;
  }

  function expr(type: Type, target: DiagnosticTarget): Expr {
    switch (type.kind) {
      case "Scalar":
        return scalarExpr(type);
      case "Model":
        if (isArrayModelType(type)) return { kind: "array", element: expr(type.indexer.value, target) };
        if (isRecordModelType(type)) return { kind: "record", value: expr(type.indexer.value, target) };
        if (!type.name) {
          unsupported("anonymous model, declare a named model", target);
          return { kind: "inline", zod: "z.unknown()" };
        }
        return ref(type, () => {
          // registered before its fields are read: a recursive model would loop otherwise
          const def: Def = { kind: "object", name: type.name, fields: [] };
          defs.set(type, def);
          def.fields = props(type).map((p) => {
            const field = expr(p.type, p);
            const key: Scalar | undefined = program.stateMap(recordKey).get(p);
            const inner = field.kind === "nullable" ? field.inner : field;
            if (key && inner.kind === "record") {
              const schema = scalarExpr(key);
              inner.key = schema.kind === "ref" && schema.def.kind === "scalar"
                ? unbranded(schema.def.zod)
                : inlineZod(schema);
            }
            return { name: p.name, type: field, optional: p.optional };
          });
          return def;
        });
      case "Enum":
        return ref(type, () => ({ kind: "enum", name: type.name, values: [...type.members.values()].map((m) => String(m.value ?? m.name)) }));
      case "Union": {
        if (type.name) return ref(type, () => unionDef(type));
        const variants = [...type.variants.values()].map((v) => v.type);
        const inner = variants.filter((t) => !isNullType(t));
        if (inner.length === 1 && variants.length === 2) return { kind: "nullable", inner: expr(inner[0], target) };
        unsupported("anonymous union other than `T | null`, declare a named union", target);
        return { kind: "inline", zod: "z.unknown()" };
      }
      case "String":
        return { kind: "inline", zod: `z.literal(${literal(type.value)})` };
      case "Number":
      case "Boolean":
        return { kind: "inline", zod: `z.literal(${type.value})` };
      case "Intrinsic":
        if (type.name === "unknown") return { kind: "inline", zod: "z.json()" };
      // fallthrough
      default:
        unsupported(`type kind ${type.kind}`, target);
        return { kind: "inline", zod: "z.unknown()" };
    }
  }

  // ---- operations -> endpoints, grouped into files ----

  const [services, httpDiagnostics] = getAllHttpServices(program);
  program.reportDiagnostics(httpDiagnostics);

  const prefix = options["path-prefix"] ?? "/";
  const groups = new Map<string, { endpoints: Endpoint[]; errors: Expr[] }>();
  const reported = new Set<string>();

  for (const service of services) {
    for (const op of service.operations) {
      const ns = (op.operation.interface?.namespace ?? op.operation.namespace)?.name ?? "";
      const file = options.files ? options.files[ns] : "contracts.ts";
      if (!file) {
        if (!reported.has(ns)) $lib.reportDiagnostic(program, { code: "unmapped", format: { ns }, target: op.operation });
        reported.add(ns);
        continue;
      }
      if (!groups.has(file)) groups.set(file, { endpoints: [], errors: [] });
      const group = groups.get(file)!;
      group.endpoints.push(endpoint(op, group.errors));
    }
  }

  function endpoint(op: HttpOperation, errors: Expr[]): Endpoint {
    const path = op.path.startsWith(prefix) ? op.path.slice(prefix.length) : op.path;
    const method = op.verb.toUpperCase();
    const query = op.parameters.parameters.filter((p) => p.type === "query");
    const body = op.parameters.body;
    let input: Endpoint["input"] = "none";
    let request: Expr | undefined;
    if (body?.bodyKind === "multipart") {
      input = "multipart";
      request = multipartRequest(body, op);
    } else if (body) {
      input = "body";
      request = expr(body.type, op.operation);
    } else if (query.length) {
      input = "query";
      request = { kind: "object", fields: query.map((q) => ({ name: q.name, type: expr(q.param.type, q.param), optional: q.param.optional })) };
    }

    let output: Endpoint["output"] = "empty";
    let response: Expr | undefined;
    for (const r of op.responses) {
      const resBody = r.responses[0]?.body;
      if (!resBody) continue;
      if (resBody.bodyKind !== "single") {
        unsupported(`${resBody.bodyKind} response body`, op.operation);
        continue;
      }
      const isError = typeof r.statusCodes === "number" ? r.statusCodes >= 400 : r.statusCodes === "*" || r.statusCodes.start >= 400;
      if (isError) {
        errors.push(expr(resBody.type, op.operation));
      } else if (resBody.type.kind === "Scalar" && resBody.type.name === "bytes") {
        output = "file";
      } else {
        output = "json";
        response = expr(resBody.type, op.operation);
      }
    }
    return { path, method, input, request, output, response };
  }

  // multipart body -> object of named parts: a file part is a Blob, any other part a scalar sent as a form field
  function multipartRequest(body: HttpOperationMultipartBody, op: HttpOperation): Expr {
    if (body.multipartKind !== "model" || isRecordModelType(body.type)) {
      unsupported("multipart body other than a model of named parts", op.operation);
      return { kind: "inline", zod: "z.unknown()" };
    }
    const fields = body.parts.map((part): Field => {
      if (part.multi) unsupported("multipart part with several values", part.property);
      const type = part.body.type;
      if (part.body.bodyKind === "file") return { name: part.name, type: { kind: "inline", zod: "z.instanceof(Blob)" }, optional: part.optional };
      if (type.kind !== "Scalar" && type.kind !== "Enum") unsupported("multipart part that is not a file, scalar or enum", part.property);
      return { name: part.name, type: expr(type, part.property), optional: part.optional };
    });
    return { kind: "object", fields };
  }

  // ---- printing ----

  function render(endpoints: Endpoint[], errors: Expr[]): string {
    const roles = new Map<Def, Set<Role>>();
    const markDef = (def: Def, role: Role) => {
      const set = roles.get(def) ?? new Set<Role>();
      roles.set(def, set);
      if (set.has(role)) return;
      set.add(role);
      for (const d of dependencies(def)) markDef(d, role);
    };
    const mark = (e: Expr, role: Role) => refs(e).forEach((d) => markDef(d, role));
    for (const e of endpoints) {
      if (e.request) mark(e.request, "request");
      if (e.response) mark(e.response, "response");
    }
    for (const e of errors) mark(e, "response");

    const reaches = (def: Def, match: (candidate: Def) => boolean, seen: Set<Def>): boolean => {
      if (seen.has(def)) return false;
      seen.add(def);
      return match(def) || dependencies(def).some((dep) => reaches(dep, match, seen));
    };
    // a definition with optional fields somewhere inside prints differently per role
    const roleSensitive = new Set([...roles.keys()].filter((def) =>
      reaches(def, (candidate) => candidate.kind === "object" && candidate.fields.some((f) => f.optional), new Set()),
    ));
    const sensitive = (def: Def): boolean => roleSensitive.has(def);
    // a role-sensitive definition used in both roles gets a second schema `XxxInput` for requests
    const instanceRole = (def: Def, role: Role): Role => (sensitive(def) ? role : roles.get(def)!.has("request") ? "request" : "response");
    const instanceName = (def: Def, role: Role) =>
      role === "request" && sensitive(def) && roles.get(def)!.has("response") ? `${def.name}Input` : def.name;

    const exprText = (e: Expr, role: Role, deferred = false): string => {
      switch (e.kind) {
        case "inline":
          return e.zod;
        case "ref": {
          const name = instanceName(e.def, role);
          return deferred ? `z.lazy((): z.ZodType<${name}> => ${name}Schema)` : `${name}Schema`;
        }
        case "nullable":
          return `${exprText(e.inner, role, deferred)}.nullable()`;
        case "array":
          return `z.array(${exprText(e.element, role, deferred)}).readonly()`;
        case "record":
          return `z.record(${e.key ?? "z.string()"}, ${exprText(e.value, role, deferred)}).readonly()`;
        case "object":
          return `z.object({ ${e.fields.map((f) => `${fieldText(f, role)}`).join(", ")} }).readonly()`;
      }
    };
    const fieldText = (f: Field, role: Role, deferred = false) => `${property(f.name)}: ${exprText(f.type, role, deferred)}${role === "request" && f.optional ? ".optional()" : ""}`;
    const linksBack = (dep: Def, def: Def) => reaches(dep, (candidate) => candidate === def, new Set());
    const cyclic = (def: Def) => dependencies(def).some((dep) => linksBack(dep, def));
    const lazyField = (f: Field, def: Def) => refs(f.type).some((dep) => linksBack(dep, def));
    // Recursive fields need an explicit output type to break TypeScript's schema inference cycle.
    const recursiveType = (expr: Expr, role: Role): string => {
      switch (expr.kind) {
        case "ref":
          return instanceName(expr.def, role);
        case "nullable":
          return `${recursiveType(expr.inner, role)} | null`;
        case "array": {
          const element = recursiveType(expr.element, role);
          return expr.element.kind === "nullable" || expr.element.kind === "array"
            ? `readonly (${element})[]`
            : `readonly ${element}[]`;
        }
        case "record":
          return `Readonly<Record<string, ${recursiveType(expr.value, role)}>>`;
        default:
          throw new Error("A recursive model field must refer to a named definition");
      }
    };

    const definitionText = (def: Def, role: Role): string => {
      const name = instanceName(def, role);
      let schema: string;
      switch (def.kind) {
        case "scalar":
          schema = def.zod;
          break;
        case "enum":
          schema = `z.enum([${def.values.map(literal).join(", ")}])`;
          break;
        case "object": {
          const lazy = def.fields.filter((f) => lazyField(f, def));
          if (lazy.length) {
            const eager = def.fields.filter((f) => !lazy.includes(f));
            const fieldsName = `${name}Fields`;
            const eagerFields = eager.map((f) => `  ${fieldText(f, role)},\n`).join("");
            const lazyFields = lazy.map((f) => `  ${fieldText(f, role, true)},\n`).join("");
            const lazyTypes = lazy.map((f) => {
              const optional = role === "request" && f.optional;
              return `  readonly ${property(f.name)}${optional ? "?" : ""}: ${recursiveType(f.type, role)}${optional ? " | undefined" : ""};\n`;
            }).join("");
            return `const ${fieldsName} = {\n${eagerFields}};\nexport type ${name} = Readonly<z.output<z.ZodObject<typeof ${fieldsName}>>> & {\n${lazyTypes}};\nexport const ${name}Schema = z.object({\n  ...${fieldsName},\n${lazyFields}}).readonly();\n`;
          }
          const lines = def.fields.map((f) => fieldText(f, role));
          schema = lines.length ? `z\n  .object({\n${lines.map((l) => `    ${l},\n`).join("")}  })\n  .readonly()` : "z.object({}).readonly()";
          break;
        }
        case "union":
          schema = `z.discriminatedUnion(${literal(def.discriminator)}, [${def.variants.map((v) => `${instanceName(v, role)}Schema`).join(", ")}])`;
          if (cyclic(def)) {
            return `export type ${name} = ${def.variants.map((v) => instanceName(v, role)).join(" | ")};\nexport const ${name}Schema: z.ZodType<${name}> = ${schema};\n`;
          }
          break;
      }
      return `export const ${name}Schema = ${schema};\nexport type ${name} = z.output<typeof ${name}Schema>;\n`;
    };

    const instances: [Def, Role][] = [...roles.entries()].flatMap(([def, set]) =>
      sensitive(def) ? [...set].map((r): [Def, Role] => [def, r]) : [[def, instanceRole(def, "request")]],
    );
    const byName = (a: [Def, Role], b: [Def, Role]) => {
      const [x, y] = [instanceName(...a), instanceName(...b)];
      return x < y ? -1 : x > y ? 1 : 0;
    };
    const emitted = new Map<string, string>();
    const emit = ([def, role]: [Def, Role]) => {
      const name = instanceName(def, role);
      if (emitted.has(name)) return;
      emitted.set(name, ""); // recursion guard; zod consts must be declared before use
      const eager = def.kind === "object"
        ? def.fields.filter((f) => !lazyField(f, def)).flatMap((f) => refs(f.type))
        : dependencies(def);
      const deps = eager.map((d): [Def, Role] => [d, instanceRole(d, role)]);
      deps.sort(byName).forEach(emit);
      emitted.delete(name);
      emitted.set(name, definitionText(def, role));
    };
    instances.sort(byName).forEach(emit);

    const payloadless = (format: string) => (format === "file" ? "z.instanceof(Blob)" : "z.undefined()");
    const endpointsText = [...endpoints]
      .sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0))
      .map(
        (e) => `  ${literal(e.path)}: {
    method: ${literal(e.method)},
    in: ${literal(e.input)},
    request: ${e.request ? exprText(e.request, "request") : payloadless(e.input)},
    out: ${literal(e.output)},
    response: ${e.response ? exprText(e.response, "response") : payloadless(e.output)},
  },
`,
      )
      .join("");

    const header = (options.header ?? []).map((l) => `// ${l}\n`).join("");
    return `${header}${header ? "\n" : ""}import { z } from "zod";
${[...emitted.values()].map((t) => `\n${t}`).join("")}
/** Все эндпоинты API: путь без префикса → метод, формат запроса и ответа. */
export const endpoints = {
${endpointsText}} as const;
`;
  }

  if (program.compilerOptions.noEmit) return;
  for (const [file, { endpoints, errors }] of groups) {
    await emitFile(program, { path: resolvePath(context.emitterOutputDir, file), content: render(endpoints, errors) });
  }
}
