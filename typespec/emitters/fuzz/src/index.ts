// OpenAPI document for the fuzzer (Schemathesis): the @typespec/openapi3 document without @noFuzz operations,
// plus links producer -> consumer derived from id scalars (a scalar extending a `@format("uuid")` scalar).
import {
  createTypeSpecLibrary,
  emitFile,
  getFormat,
  isArrayModelType,
  resolvePath,
  walkPropertiesInherited,
  type DecoratorContext,
  type EmitContext,
  type Interface,
  type JSONSchemaType,
  type Operation,
  type Program,
  type Scalar,
  type Type,
} from "@typespec/compiler";
import { getAllHttpServices, type HttpOperation } from "@typespec/http";
import { getOpenAPI3 } from "@typespec/openapi3";

export interface FuzzEmitterOptions {
  "output-file"?: string; // relative to the emitter output dir
  // what the server sends for a `void` response (OpenAPI says 204, no body); same as the axum emitter options
  "void-status"?: number;
  "void-body"?: "none" | "unit"; // "unit": `{}` as application/json
}

export const $lib = createTypeSpecLibrary({
  name: "typespec-fuzz-emitter",
  diagnostics: {
    "blank-reason": {
      severity: "error",
      messages: { default: "@noFuzz needs a non-blank reason" },
    },
    "versioned-service": {
      severity: "error",
      messages: { default: "Versioned services are not supported by the fuzz emitter" },
    },
  },
  emitter: {
    options: {
      type: "object",
      additionalProperties: false,
      properties: {
        "output-file": { type: "string", nullable: true },
        "void-status": { type: "integer", nullable: true },
        "void-body": { type: "string", enum: ["none", "unit"], nullable: true },
      },
    } as JSONSchemaType<FuzzEmitterOptions>,
  },
});

const noFuzzKey = $lib.createStateSymbol("noFuzz");

// not exported as `$noFuzz`: an exported `$` function would also register as a global decorator
function noFuzzDecorator(context: DecoratorContext, target: Operation | Interface, reason: string) {
  if (reason.trim() === "") {
    $lib.reportDiagnostic(context.program, { code: "blank-reason", target: context.decoratorTarget });
    return;
  }
  context.program.stateMap(noFuzzKey).set(target, reason);
}

/** @internal */
export const $decorators = { "TypeSpec.Fuzz": { noFuzz: noFuzzDecorator } };

function isExcluded(program: Program, op: Operation): boolean {
  const excluded = program.stateMap(noFuzzKey);
  return excluded.has(op) || (op.interface !== undefined && excluded.has(op.interface));
}

function isIdScalar(program: Program, scalar: Scalar): boolean {
  return scalar.baseScalar !== undefined && getFormat(program, scalar.baseScalar) === "uuid";
}

/** Id scalar name -> JSON pointer of the first (shallowest) field of that type in a response body. */
function producedIds(program: Program, type: Type): Map<string, string> {
  const found = new Map<string, { pointer: string; depth: number }>();
  const seen = new Set<Type>();
  const walk = (t: Type, pointer: string, depth: number) => {
    if (depth > 4 || seen.has(t)) return;
    switch (t.kind) {
      case "Scalar": {
        if (!isIdScalar(program, t)) return;
        const prev = found.get(t.name);
        if (prev === undefined || prev.depth > depth) found.set(t.name, { pointer, depth });
        return;
      }
      case "Union":
        for (const variant of t.variants.values()) walk(variant.type, pointer, depth);
        return;
      case "Model":
        if (isArrayModelType(t)) {
          walk(t.indexer.value, `${pointer}/0`, depth + 1);
          return;
        }
        seen.add(t);
        for (const prop of walkPropertiesInherited(t)) walk(prop.type, `${pointer}/${prop.name}`, depth + 1);
        seen.delete(t);
        return;
      default:
        return;
    }
  };
  walk(type, "", 0);
  return new Map([...found].map(([name, { pointer }]) => [name, pointer]));
}

/** Id scalar name of a top-level field type (`T` or `T | null`), if it is an id. */
function idOf(program: Program, type: Type): string | undefined {
  if (type.kind === "Scalar") return isIdScalar(program, type) ? type.name : undefined;
  if (type.kind === "Union") {
    for (const variant of type.variants.values()) {
      const id = idOf(program, variant.type);
      if (id !== undefined) return id;
    }
  }
  return undefined;
}

interface Consumer {
  op: HttpOperation;
  body: Map<string, string>; // body field -> id scalar name
  query: Map<string, string>; // query parameter -> id scalar name
}

// shortcut: only top-level body fields and query parameters are linked; nested ids (filters) get random values
function consumerOf(program: Program, op: HttpOperation): Consumer {
  const body = new Map<string, string>();
  const bodyType = op.parameters.body?.type;
  if (bodyType?.kind === "Model" && !isArrayModelType(bodyType)) {
    for (const prop of walkPropertiesInherited(bodyType)) {
      const id = idOf(program, prop.type);
      if (id !== undefined) body.set(prop.name, id);
    }
  }
  const query = new Map<string, string>();
  for (const param of op.parameters.parameters) {
    if (param.type !== "query") continue;
    const id = idOf(program, param.param.type);
    if (id !== undefined) query.set(param.name, id);
  }
  return { op, body, query };
}

function isSuccess(status: HttpOperation["responses"][number]["statusCodes"]): boolean {
  return typeof status === "number" ? status >= 200 && status < 300 : status !== "*" && status.start >= 200 && status.end < 300;
}

type Json = Record<string, any>;

export async function $onEmit(context: EmitContext<FuzzEmitterOptions>) {
  const program = context.program;
  if (program.compilerOptions.noEmit) return;

  const [record] = await getOpenAPI3(program);
  if (record === undefined) return;
  if (record.versioned) {
    $lib.reportDiagnostic(program, { code: "versioned-service", target: record.service.type });
    return;
  }
  const document = record.document as Json;
  const [services] = getAllHttpServices(program);
  const operations = services.flatMap((s) => s.operations);

  const docOperation = (op: HttpOperation): Json | undefined => document.paths?.[op.path]?.[op.verb];

  const kept: HttpOperation[] = [];
  for (const op of operations) {
    if (!isExcluded(program, op.operation)) {
      kept.push(op);
      continue;
    }
    const pathItem = document.paths?.[op.path];
    if (pathItem === undefined) continue;
    delete pathItem[op.verb];
    if (!["get", "put", "post", "delete", "patch", "head", "options", "trace"].some((verb) => verb in pathItem)) {
      delete document.paths[op.path];
    }
  }

  const voidStatus = context.options["void-status"];
  if (voidStatus !== undefined) {
    const voidResponse = (response: Json): Json =>
      context.options["void-body"] === "unit"
        ? { ...response, content: { "application/json": { schema: { type: "object", maxProperties: 0 } } } }
        : response;
    for (const op of kept) {
      const responses = docOperation(op)?.responses;
      if (responses?.["204"] === undefined || String(voidStatus) in responses) continue;
      const { "204": empty, ...rest } = responses;
      docOperation(op)!.responses = { [String(voidStatus)]: voidResponse(empty), ...rest };
    }
  }

  const consumers = kept.map((op) => consumerOf(program, op)).filter((c) => c.body.size > 0 || c.query.size > 0);

  for (const producer of kept) {
    const produced = new Map<string, string>();
    for (const response of producer.responses) {
      if (!isSuccess(response.statusCodes)) continue;
      for (const content of response.responses) {
        if (content.body === undefined || content.body.bodyKind !== "single") continue;
        for (const [id, pointer] of producedIds(program, content.body.type)) {
          if (!produced.has(id)) produced.set(id, pointer);
        }
      }
    }
    if (produced.size === 0) continue;

    const links: Json = {};
    for (const consumer of consumers) {
      if (consumer.op === producer) continue;
      const operationId = docOperation(consumer.op)?.operationId;
      if (operationId === undefined) continue;
      const pick = (fields: Map<string, string>) =>
        Object.fromEntries(
          [...fields].filter(([, id]) => produced.has(id)).map(([name, id]) => [name, `$response.body#${produced.get(id)}`]),
        );
      const requestBody = pick(consumer.body);
      const parameters = pick(consumer.query);
      if (Object.keys(requestBody).length === 0 && Object.keys(parameters).length === 0) continue;
      links[operationId] = {
        operationId,
        ...(Object.keys(parameters).length > 0 && {
          parameters: Object.fromEntries(Object.entries(parameters).map(([name, expr]) => [`query.${name}`, expr])),
        }),
        ...(Object.keys(requestBody).length > 0 && { requestBody }),
      };
    }
    if (Object.keys(links).length === 0) continue;

    const responses = docOperation(producer)?.responses ?? {};
    for (const [status, response] of Object.entries<Json>(responses)) {
      if (/^2\d\d$/.test(status) && !("$ref" in response)) response.links = links;
    }
  }

  await emitFile(program, {
    path: resolvePath(context.emitterOutputDir, context.options["output-file"] ?? "openapi.json"),
    content: JSON.stringify(document, null, 2) + "\n",
  });
}
