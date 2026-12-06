import {
  createTypeSpecLibrary,
  emitFile,
  getDiscriminatedUnion,
  getDoc,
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
  type Value,
} from "@typespec/compiler";
import { getAllHttpServices, getAuthenticationForOperation, type HttpOperation } from "@typespec/http";

export interface SwiftClientEmitterOptions {
  // operations of these namespaces (an operation's interface namespace or its own) go to <Namespace>Api; unset: all
  namespaces?: string[];
  // relative to the emitter output dir, or absolute
  "output-dir"?: string;
  // stripped from operation paths: they are resolved against the base URL of the client
  "path-prefix"?: string;
}

export const $lib = createTypeSpecLibrary({
  name: "typespec-swift-client-emitter",
  diagnostics: {
    unsupported: {
      severity: "error",
      messages: { default: paramMessage`Not supported by the swift-client emitter yet: ${"what"}` },
    },
  },
  emitter: {
    options: {
      type: "object",
      additionalProperties: false,
      properties: {
        namespaces: { type: "array", items: { type: "string" }, nullable: true },
        "output-dir": { type: "string", nullable: true },
        "path-prefix": { type: "string", nullable: true },
      },
    } as JSONSchemaType<SwiftClientEmitterOptions>,
  },
});

// temporal: a scalar over it is the type itself, never a nominal id
const stdScalars: Record<string, { swift: string; temporal?: boolean }> = {
  string: { swift: "String" },
  boolean: { swift: "Bool" },
  int8: { swift: "Int" },
  int16: { swift: "Int" },
  int32: { swift: "Int" },
  int64: { swift: "Int64" },
  float32: { swift: "Float" },
  float64: { swift: "Double" },
  plainDate: { swift: "LocalDate", temporal: true },
  plainTime: { swift: "LocalTime", temporal: true },
  // shortcut: offsetDateTime maps to Date and drops the offset, as the server models do
  offsetDateTime: { swift: "Date", temporal: true },
  utcDateTime: { swift: "Date", temporal: true },
};

const keywords = new Set(
  "Any Self Type as associatedtype break case catch class continue default defer deinit do else enum extension fallthrough false fileprivate for func guard if import in init inout internal is let nil open operator private protocol public repeat rethrows return self static struct subscript super switch throw throws true try typealias var where while".split(
    " ",
  ),
);
const identifier = /^[A-Za-z_][A-Za-z0-9_]*$/;
const id = (name: string) => (keywords.has(name) ? `\`${name}\`` : name);
// RUB → rub, LAST_MONTH → lastMonth, system_fee → systemFee, Asc → asc
const caseName = (name: string) =>
  id(
    /_|^[A-Z0-9]+$/.test(name)
      ? name
          .toLowerCase()
          .split("_")
          .filter(Boolean)
          .map((w, i) => (i ? w[0].toUpperCase() + w.slice(1) : w))
          .join("")
      : name[0].toLowerCase() + name.slice(1),
  );
const header = "// Сгенерировано эмиттером typespec-swift-client-emitter из спеки typespec/main.tsp.\n// Не редактировать вручную: после изменения спеки выполните `mise run generate`.\n// swift-format-ignore-file\n\n";

export async function $onEmit(context: EmitContext<SwiftClientEmitterOptions>) {
  const { program, options } = context;
  const unsupported = (what: string, target: DiagnosticTarget) =>
    $lib.reportDiagnostic(program, { code: "unsupported", format: { what }, target });

  // named types the printed code refers to; each is printed into Models.swift
  const reached = new Set<Model | Enum | Union | Scalar>();

  const isStd = (scalar: Scalar) => scalar.namespace?.name === "TypeSpec";

  function stdOf(scalar: Scalar): Scalar | undefined {
    for (let s: Scalar | undefined = scalar; s; s = s.baseScalar) if (isStd(s)) return s;
    return undefined;
  }

  // a scalar declared over another declared scalar (`ClientId extends Uuid`) is a nominal id, a struct;
  // a constraint, a pattern or a temporal base only describe the value, it maps to the Swift type of its base
  function isNominal(scalar: Scalar): boolean {
    if (isStd(scalar) || !scalar.baseScalar || isStd(scalar.baseScalar)) return false;
    const constrained = [getMinLength, getMaxLength, getMinValue, getMaxValue].some((get) => get(program, scalar) !== undefined);
    const std = stdOf(scalar);
    return !constrained && !getPattern(program, scalar) && !!std && !!stdScalars[std.name] && !stdScalars[std.name].temporal;
  }

  function scalarType(scalar: Scalar, target: DiagnosticTarget): string {
    const std = stdOf(scalar);
    const info = std && stdScalars[std.name];
    if (!info) {
      unsupported(`scalar ${scalar.name}`, target);
      return "Never";
    }
    if (isNominal(scalar)) {
      reached.add(scalar);
      return id(scalar.name);
    }
    return info.swift;
  }

  function nonNull(type: Type): Type {
    if (type.kind !== "Union" || type.name) return type;
    const variants = [...type.variants.values()].map((v) => v.type).filter((t) => !isNullType(t));
    return variants.length === 1 ? variants[0] : type;
  }

  function swiftType(type: Type, target: DiagnosticTarget): string {
    switch (type.kind) {
      case "Scalar":
        return scalarType(type, target);
      case "Model":
        if (isArrayModelType(type)) return `[${swiftType(type.indexer.value, target)}]`;
        if (isRecordModelType(type)) return `[String: ${swiftType(type.indexer.value, target)}]`;
        if (!type.name) {
          unsupported("anonymous model, declare a named model", target);
          return "Never";
        }
        reached.add(type);
        return id(type.name);
      case "Enum":
        reached.add(type);
        return id(type.name);
      case "Union": {
        if (type.name) {
          if (!getDiscriminatedUnion(program, type)[0]) unsupported("unions without @discriminated", type);
          reached.add(type);
          return id(type.name);
        }
        const inner = nonNull(type);
        if (inner !== type && type.variants.size === 2) return `${swiftType(inner, target)}?`;
        unsupported("anonymous union other than `T | null`, declare a named union", target);
        return "Never";
      }
      default:
        unsupported(`type kind ${type.kind}`, target);
        return "Never";
    }
  }

  function doc(type: Type, indent = ""): string {
    const text = getDoc(program, type);
    if (!text) return "";
    return text
      .split("\n")
      .map((l) => `${indent}///${l ? ` ${l}` : ""}\n`)
      .join("");
  }

  function swiftValue(value: Value, type: Type, target: DiagnosticTarget): string {
    const t = nonNull(type);
    switch (value.valueKind) {
      case "NullValue":
        return "nil";
      case "BooleanValue":
        return String(value.value);
      case "StringValue":
        return JSON.stringify(value.value);
      case "NumericValue":
        if (t.kind === "Scalar" && isNominal(t)) unsupported("default value of a nominal scalar", target);
        return value.value.toString();
      case "EnumValue":
        return `.${caseName(value.value.name)}`;
      default:
        unsupported(`default value of kind ${value.valueKind}`, target);
        return "nil";
    }
  }

  function fieldName(name: string, target: DiagnosticTarget): string {
    if (!identifier.test(name)) unsupported(`name ${name} that is not a Swift identifier`, target);
    return id(name);
  }

  // ---- operations -> <Namespace>Api.swift ----

  const [services, httpDiagnostics] = getAllHttpServices(program);
  program.reportDiagnostics(httpDiagnostics);

  const prefix = options["path-prefix"] ?? "/";
  const groups = new Map<string, HttpOperation[]>();
  for (const service of services) {
    for (const op of service.operations) {
      const ns = (op.operation.interface?.namespace ?? op.operation.namespace)?.name ?? "";
      if (options.namespaces && !options.namespaces.includes(ns)) continue;
      const name = ns || "Service";
      if (!groups.has(name)) groups.set(name, []);
      groups.get(name)!.push(op);
    }
  }

  const files: Record<string, string> = {};
  for (const [group, ops] of groups) {
    const names = new Set<string>();
    const methods: string[] = [];
    const impls: string[] = [];
    for (const op of [...ops].sort((a, b) => (a.operation.name < b.operation.name ? -1 : 1))) {
      if (names.has(op.operation.name)) unsupported(`operation name ${op.operation.name} used twice in ${group}`, op.operation);
      names.add(op.operation.name);
      const [method, impl] = operation(op);
      methods.push(method);
      impls.push(impl);
    }
    const api = `${group}Api`;
    files[`${api}.swift`] = `${header}import Foundation

/// Клиентский API ${group}: метод на операцию спеки, ошибки — значения \`ApiError\`.
protocol ${api}: Sendable {
${methods.join("\n")}}

/// \`${api}\` поверх транспорта: адрес, токен доступа и заголовки добавляет \`ApiTransport\`.
struct URLSession${api}: ${api} {
    let client: ApiClient

${impls.join("\n")}}
`;
  }

  // false for an anonymous operation: the transport adds no token and does not refresh on its 401
  function authorized(op: HttpOperation): boolean {
    const auth = getAuthenticationForOperation(program, op.operation);
    const anonymous = !!auth && auth.options.every((o) => o.schemes.every((s) => s.type === "noAuth"));
    if (auth && !anonymous && auth.options.some((o) => o.schemes.some((s) => s.type === "noAuth")))
      unsupported("optional auth (a scheme together with NoAuth)", op.operation);
    return !anonymous;
  }

  // a query parameter or form field value: an `ApiText` (a nominal id gives its value)
  function textValue(valueType: Type, target: DiagnosticTarget, name: string, nullable: boolean): string {
    const type = nonNull(valueType);
    if (type.kind !== "Scalar") {
      unsupported(`parameter or part of type ${type.kind}, use a scalar`, target);
      return name;
    }
    return isNominal(type) ? `${name}${nullable ? "?" : ""}.value` : name;
  }

  function operation(op: HttpOperation): [string, string] {
    const { operation, parameters } = op;
    const name = fieldName(operation.name, operation);
    const path = op.path.startsWith(prefix) ? op.path.slice(prefix.length) : op.path.replace(/^\//, "");
    const args: string[] = [];
    const query: string[] = [];
    const formLines: string[] = [];
    let jsonBody: string | undefined;
    const body = parameters.body;

    for (const prop of operation.parameters.properties.values()) {
      const p = fieldName(prop.name, prop);
      const http = parameters.parameters.find((x) => x.param === prop);
      if (http) {
        // a literal (contentType: "multipart/form-data") constrains the request, it carries no data
        if (prop.type.kind === "String") continue;
        if (http.type !== "query") {
          unsupported(`${http.type} parameter, pass it in the query or the body`, prop);
          continue;
        }
        const nullable = prop.optional || nonNull(prop.type) !== prop.type;
        if (prop.defaultValue) unsupported("query parameter with a default value", prop);
        args.push(`${p}: ${swiftType(nonNull(prop.type), prop)}${nullable ? "?" : ""}`);
        query.push(`queryItem("${http.name}", ${textValue(prop.type, prop, p, nullable)})`);
      } else if (body?.property === prop && body.bodyKind === "multipart") {
        if (op.verb !== "post") unsupported("multipart body of a method other than POST", operation);
        if (body.multipartKind !== "model" || isRecordModelType(body.type)) {
          unsupported("multipart body other than a model of named parts", operation);
          continue;
        }
        for (const part of body.parts) {
          const partName = fieldName(part.name ?? "", part.property);
          if (part.multi || part.optional) unsupported("multipart part that is optional or has several values", part.property);
          if (part.body.bodyKind === "file") {
            args.push(`${partName}: UploadFile`);
          } else {
            args.push(`${partName}: ${swiftType(part.body.type, part.property)}`);
          }
          const value = part.body.bodyKind === "file" ? partName : textValue(part.body.type, part.property, partName, false);
          formLines.push(`form.append("${part.name}", ${value})`);
        }
      } else if (body?.property === prop) {
        args.push(`${p}: ${swiftType(prop.type, prop)}`);
        jsonBody = p;
      } else {
        unsupported("implicit request body, mark the parameter with @body", prop);
      }
    }

    const ok = op.responses.filter((r) => {
      const code = r.statusCodes;
      return typeof code === "number" ? code < 400 : code !== "*" && code.start < 400;
    });
    if (ok.length > 1) unsupported("several success responses", operation);
    const resBody = ok[0]?.responses[0]?.body;
    let ret = "Void";
    if (resBody) {
      if (resBody.bodyKind !== "single") unsupported(`${resBody.bodyKind} response body`, operation);
      else ret = swiftType(resBody.type, operation);
    }
    const signature = `func ${name}(${args.join(", ")}) async -> ApiResult<${ret}>`;
    const method = `${doc(operation, "    ")}    ${signature}\n`;

    const callArgs = [`.${op.verb}`, `"${path}"`];
    if (query.length) callArgs.push(`query: [\n${query.map((q) => `            ${q},\n`).join("")}        ]`);
    if (jsonBody) callArgs.push(`body: .json(${jsonBody})`);
    if (formLines.length) callArgs.push("body: .multipart(form)");
    if (!authorized(op)) callArgs.push("authorized: false");
    const call = `await client.${ret === "Void" ? "void" : "json"}(${callArgs.join(", ")})`;
    const form = formLines.length ? `        var form = MultipartForm()\n${formLines.map((l) => `        ${l}\n`).join("")}` : "";
    const impl = `    ${signature} {\n${form}        ${form ? "return " : ""}${call}\n    }\n`;
    return [method, impl];
  }

  // ---- Models.swift: the types reached from operations, and the types they reach ----

  // model -> discriminated union it is a variant of; the union writes the discriminator itself
  const variantOf = new Map<Model, { union: string; discriminator: string }>();

  function printModel(model: Model): string {
    const parent = variantOf.get(model);
    const props = (m: Model): ModelProperty[] => [...(m.baseModel ? props(m.baseModel) : []), ...m.properties.values()];
    const fields = props(model)
      .filter((p) => p.name !== parent?.discriminator)
      .map((p) => {
        let type = swiftType(p.type, p);
        const nullable = type.endsWith("?");
        const def = p.defaultValue ? swiftValue(p.defaultValue, p.type, p) : undefined;
        if (p.optional && !nullable && !def) type += "?";
        return { prop: p, name: fieldName(p.name, p), type, def, nullRequired: nullable && !p.optional };
      });
    const decls = fields.map(
      (f) => `${doc(f.prop, "    ")}    ${f.def || f.type.endsWith("?") ? "var" : "let"} ${f.name}: ${f.type}${f.def ? ` = ${f.def}` : ""}\n`,
    );
    const struct = `${doc(model)}struct ${id(model.name)}: Codable, Hashable, Sendable {\n${decls.join("")}}\n`;
    // synthesized Codable fails on a missing field with a default and omits null of a required nullable field
    if (!fields.some((f) => f.def || f.nullRequired)) return struct;
    const decode = fields.map((f) => {
      const optional = f.type.endsWith("?");
      const base = optional ? f.type.slice(0, -1) : f.type;
      const read = `try container.${optional || f.def ? "decodeIfPresent" : "decode"}(${base}.self, forKey: .${f.name})`;
      return `        ${f.name} = ${read}${f.def && f.def !== "nil" ? ` ?? ${f.def}` : ""}\n`;
    });
    const encode = fields.map(
      (f) => `        try container.${f.type.endsWith("?") && !f.nullRequired ? "encodeIfPresent" : "encode"}(${f.name}, forKey: .${f.name})\n`,
    );
    return `${struct}
extension ${id(model.name)} {
    enum CodingKeys: String, CodingKey {
${fields.map((f) => `        case ${f.name}\n`).join("")}    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
${decode.join("")}    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
${encode.join("")}    }
}
`;
  }

  function printEnum(e: Enum): string {
    const members = [...e.members.values()].map((m) => {
      if (typeof m.value === "number") unsupported("numeric enum values", m);
      return `${doc(m, "    ")}    case ${caseName(m.name)} = ${JSON.stringify(m.value ?? m.name)}\n`;
    });
    return `${doc(e)}enum ${id(e.name)}: String, Codable, Hashable, Sendable {\n${members.join("")}}\n`;
  }

  function printUnion(u: Union): string {
    const [disc] = getDiscriminatedUnion(program, u);
    if (!disc) return "";
    if (disc.options.envelope !== "none") unsupported("discriminated unions with an envelope", u);
    const discriminator = disc.options.discriminatorPropertyName;
    const variants: { tag: string; name: string; model: string }[] = [];
    for (const [tag, type] of disc.variants) {
      if (type.kind !== "Model" || !type.name) {
        unsupported("discriminated union variants that are not named models", u);
        continue;
      }
      if (typeof tag !== "string" || !identifier.test(tag)) unsupported(`discriminator value ${String(tag)} that is not a Swift identifier`, u);
      if (variantOf.has(type)) unsupported(`model ${type.name} in several discriminated unions`, type);
      variantOf.set(type, { union: u.name!, discriminator });
      reached.add(type);
      variants.push({ tag: String(tag), name: caseName(String(tag)), model: id(type.name) });
    }
    const key = id(discriminator);
    return `${doc(u)}enum ${id(u.name!)}: Codable, Hashable, Sendable {
${variants.map((v) => `    case ${v.name}(${v.model})\n`).join("")}
    private enum Discriminator: String, CodingKey {
        case ${key} = ${JSON.stringify(discriminator)}
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Discriminator.self)
        let tag = try container.decode(String.self, forKey: .${key})
        switch tag {
${variants.map((v) => `        case ${JSON.stringify(v.tag)}: self = .${v.name}(try ${v.model}(from: decoder))\n`).join("")}        default:
            throw DecodingError.dataCorruptedError(forKey: .${key}, in: container, debugDescription: "Неизвестный вариант \\(tag)")
        }
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: Discriminator.self)
        switch self {
${variants
  .map(
    (v) =>
      `        case .${v.name}(let value):\n            try container.encode(${JSON.stringify(v.tag)}, forKey: .${key})\n            try value.encode(to: encoder)\n`,
  )
  .join("")}        }
    }
}
`;
  }

  function printScalar(s: Scalar): string {
    const swift = stdScalars[stdOf(s)!.name].swift;
    return `${doc(s)}struct ${id(s.name)}: Codable, Hashable, Sendable {
    let value: ${swift}

    init(_ value: ${swift}) {
        self.value = value
    }

    init(from decoder: any Decoder) throws {
        value = try decoder.singleValueContainer().decode(${swift}.self)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }
}
`;
  }

  if (groups.size) {
    const printed = new Map<Type, { name: string; code: string }>();
    // printing a type reaches the types of its fields; unions go first so their variants know their parent
    for (let pending = [...reached]; pending.length; pending = [...reached].filter((t) => !printed.has(t))) {
      pending.sort((a, b) => Number(b.kind === "Union") - Number(a.kind === "Union"));
      for (const type of pending) {
        if (printed.has(type)) continue;
        printed.set(type, { name: String(type.name), code: "" });
        const code =
          type.kind === "Model" ? printModel(type) : type.kind === "Enum" ? printEnum(type) : type.kind === "Union" ? printUnion(type) : printScalar(type);
        printed.set(type, { name: String(type.name), code });
      }
    }
    // a variant printed before its union (reached from a field first) is printed again without its discriminator
    for (const model of variantOf.keys()) printed.set(model, { name: model.name, code: printModel(model) });
    const defs = [...printed.values()].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
    files["Models.swift"] = `${header}import Foundation\n${defs.map((d) => `\n${d.code}`).join("")}`;
    files["ApiSupport.swift"] = `${header}${runtime}`;
  }

  if (program.compilerOptions.noEmit) return;
  const outputDir = resolvePath(context.emitterOutputDir, options["output-dir"] ?? ".");
  for (const [path, content] of Object.entries(files)) {
    await emitFile(program, { path: resolvePath(outputDir, path), content });
  }
}

// shared by every generated client: results, errors, transport, dates and the HTTP helpers its methods call
const runtime = `import Foundation

/// Результат вызова API: значение или ошибка. Ошибки — значения, а не исключения.
enum ApiResult<T: Sendable>: Sendable {
    /// Успешный ответ со значением.
    case success(T)
    /// Неуспешный вызов с ошибкой.
    case failure(ApiError)
}

/// Ошибка вызова API; места обработки разбирают варианты исчерпывающим \`switch\`.
enum ApiError: Error, Hashable, Sendable {
    /// Сервер отклонил запрос (4xx) с кодом \`status\`: \`code\` и \`message\` из \`ErrorResponse\`, пустые без него.
    case business(status: Int, code: String, message: String)
    /// Нет действующего сеанса: 401, и обновить сеанс не удалось.
    case unauthenticated
    /// Сеть недоступна или сервер ответил 5xx.
    case unavailable
    /// Ответ эндпоинта \`endpoint\` не совпал с контрактом: \`details\`.
    case contract(endpoint: String, details: String)
}

/// Отправка запроса: \`authorized\` — нужен ли токен доступа (у операций \`NoAuth\` его нет, и их 401 не обновляет сеанс).
protocol ApiTransport: Sendable {
    /// Ответ на запрос \`request\`; бросает, если ответа нет (сеть, отмена).
    func send(_ request: URLRequest, authorized: Bool) async throws -> (Data, HTTPURLResponse)
}

/// HTTP-метод операции.
enum HttpMethod: String, Sendable {
    case get = "GET"
    case post = "POST"
    case put = "PUT"
    case patch = "PATCH"
    case delete = "DELETE"
    case head = "HEAD"
}

/// Тело запроса: JSON или multipart-форма.
enum RequestBody: Sendable {
    case json(any Encodable & Sendable)
    case multipart(MultipartForm)
}

/// Файл multipart-части: имя \`fileName\`, тип \`contentType\` и содержимое \`data\` в памяти — тело можно отправить повторно.
struct UploadFile: Sendable {
    let fileName: String
    let contentType: String
    let data: Data
}

/// Значение, которое передаётся текстом: параметр запроса или поле формы.
protocol ApiText {
    /// Текст значения в запросе.
    var apiText: String { get }
}

extension String: ApiText {
    var apiText: String { self }
}

extension Int: ApiText {
    var apiText: String { String(self) }
}

extension Int64: ApiText {
    var apiText: String { String(self) }
}

extension Float: ApiText {
    var apiText: String { String(self) }
}

extension Double: ApiText {
    var apiText: String { String(self) }
}

extension Bool: ApiText {
    var apiText: String { String(self) }
}

extension Date: ApiText {
    var apiText: String { formatted(.iso8601) }
}

/// Параметр запроса \`name\`; \`nil\` для отсутствующего значения — такой параметр не передаётся.
func queryItem(_ name: String, _ value: (any ApiText)?) -> URLQueryItem? {
    value.map { URLQueryItem(name: name, value: $0.apiText) }
}

/// Тело \`multipart/form-data\`, собранное в памяти.
struct MultipartForm: Sendable {
    /// Граница частей.
    let boundary = "Boundary-\\(UUID().uuidString)"
    /// Части без завершающей границы.
    private(set) var parts = Data()

    /// Добавляет текстовое поле \`name\`.
    mutating func append(_ name: String, _ value: some ApiText) {
        parts.append(Data("--\\(boundary)\\r\\nContent-Disposition: form-data; name=\\"\\(name)\\"\\r\\n\\r\\n\\(value.apiText)\\r\\n".utf8))
    }

    /// Добавляет файл \`file\` под именем \`name\`.
    mutating func append(_ name: String, _ file: UploadFile) {
        let fileName = file.fileName.replacingOccurrences(of: "\\"", with: "")
        parts.append(Data("--\\(boundary)\\r\\nContent-Disposition: form-data; name=\\"\\(name)\\"; filename=\\"\\(fileName)\\"\\r\\n".utf8))
        parts.append(Data("Content-Type: \\(file.contentType)\\r\\n\\r\\n".utf8))
        parts.append(file.data)
        parts.append(Data("\\r\\n".utf8))
    }

    /// Готовое тело с завершающей границей.
    var body: Data { parts + Data("--\\(boundary)--\\r\\n".utf8) }
}

/// Вызовы операций: базовый адрес \`baseURL\` (\`…/api/\`) и транспорт \`transport\`.
struct ApiClient: Sendable {
    let baseURL: URL
    let transport: any ApiTransport

    /// Ответ операции с JSON-телом типа \`T\`.
    func json<T: Decodable & Sendable>(
        _ method: HttpMethod, _ path: String, query: [URLQueryItem?] = [], body: RequestBody? = nil, authorized: Bool = true
    ) async -> ApiResult<T> {
        switch await send(method, path, query, body, authorized) {
        case .failure(let error):
            return .failure(error)
        case .success(let data):
            do {
                return .success(try apiDecoder().decode(T.self, from: data))
            } catch {
                return .failure(.contract(endpoint: path, details: String(describing: error)))
            }
        }
    }

    /// Ответ операции без тела ответа.
    func void(
        _ method: HttpMethod, _ path: String, query: [URLQueryItem?] = [], body: RequestBody? = nil, authorized: Bool = true
    ) async -> ApiResult<Void> {
        switch await send(method, path, query, body, authorized) {
        case .failure(let error): .failure(error)
        case .success: .success(())
        }
    }

    private func send(
        _ method: HttpMethod, _ path: String, _ query: [URLQueryItem?], _ body: RequestBody?, _ authorized: Bool
    ) async -> ApiResult<Data> {
        var url = baseURL.appending(path: path)
        let items = query.compactMap { $0 }
        if !items.isEmpty {
            url.append(queryItems: items)
        }
        var request = URLRequest(url: url)
        request.httpMethod = method.rawValue
        switch body {
        case .json(let value):
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            do {
                request.httpBody = try apiEncoder().encode(value)
            } catch {
                return .failure(.contract(endpoint: path, details: String(describing: error)))
            }
        case .multipart(let form):
            request.setValue("multipart/form-data; boundary=\\(form.boundary)", forHTTPHeaderField: "Content-Type")
            request.httpBody = form.body
        case nil:
            break
        }
        let data: Data
        let response: HTTPURLResponse
        do {
            (data, response) = try await transport.send(request, authorized: authorized)
        } catch {
            return .failure(.unavailable)
        }
        if (200..<300).contains(response.statusCode) {
            return .success(data)
        }
        return .failure(apiFailure(status: response.statusCode, body: data))
    }
}

/// Ошибка по неуспешному ответу со статусом \`status\` и телом \`body\`.
func apiFailure(status: Int, body: Data) -> ApiError {
    if status == 401 {
        return .unauthenticated
    }
    guard (400..<500).contains(status) else {
        return .unavailable
    }
    let object = (try? JSONSerialization.jsonObject(with: body)) as? [String: Any]
    return .business(status: status, code: object?["code"] as? String ?? "", message: object?["message"] as? String ?? "")
}

/// JSON-декодер ответов: момент времени — ISO 8601 с долями секунды и без.
func apiDecoder() -> JSONDecoder {
    let decoder = JSONDecoder()
    decoder.dateDecodingStrategy = .custom { decoder in
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        if let date = try? Date.ISO8601FormatStyle(includingFractionalSeconds: true).parse(text) {
            return date
        }
        if let date = try? Date.ISO8601FormatStyle().parse(text) {
            return date
        }
        throw DecodingError.dataCorruptedError(in: container, debugDescription: "Не ISO 8601: \\(text)")
    }
    return decoder
}

/// JSON-кодировщик тел запросов: момент времени — ISO 8601.
func apiEncoder() -> JSONEncoder {
    let encoder = JSONEncoder()
    encoder.dateEncodingStrategy = .iso8601
    return encoder
}

/// Дата без времени и пояса, в JSON — \`YYYY-MM-DD\`.
struct LocalDate: Codable, Hashable, Comparable, Sendable, CustomStringConvertible, ApiText {
    let year: Int
    let month: Int
    let day: Int

    init(year: Int, month: Int, day: Int) {
        self.year = year
        self.month = month
        self.day = day
    }

    /// Дата из текста \`YYYY-MM-DD\`; \`nil\`, если текст не такой.
    init?(_ text: String) {
        let parts = text.split(separator: "-", omittingEmptySubsequences: false)
        guard parts.count == 3, parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
            let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2]),
            (1...12).contains(month), (1...31).contains(day)
        else {
            return nil
        }
        self.init(year: year, month: month, day: day)
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        guard let date = LocalDate(text) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "Не дата YYYY-MM-DD: \\(text)")
        }
        self = date
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(description)
    }

    var description: String {
        String(format: "%04d-%02d-%02d", year, month, day)
    }

    var apiText: String { description }

    /// Компоненты даты для \`Calendar\`.
    var components: DateComponents {
        DateComponents(year: year, month: month, day: day)
    }

    static func < (lhs: LocalDate, rhs: LocalDate) -> Bool {
        (lhs.year, lhs.month, lhs.day) < (rhs.year, rhs.month, rhs.day)
    }
}

/// Время суток без даты и пояса, в JSON — \`HH:mm\` или \`HH:mm:ss\` (доли секунды отбрасываются).
struct LocalTime: Codable, Hashable, Comparable, Sendable, CustomStringConvertible, ApiText {
    let hour: Int
    let minute: Int
    let second: Int

    init(hour: Int, minute: Int, second: Int = 0) {
        self.hour = hour
        self.minute = minute
        self.second = second
    }

    /// Время из текста \`HH:mm[:ss[.доли]]\`; \`nil\`, если текст не такой.
    init?(_ text: String) {
        let parts = text.split(separator: ":", omittingEmptySubsequences: false)
        guard (2...3).contains(parts.count), parts[0].count == 2, parts[1].count == 2,
            let hour = Int(parts[0]), let minute = Int(parts[1]), (0..<24).contains(hour), (0..<60).contains(minute)
        else {
            return nil
        }
        var second = 0
        if parts.count == 3 {
            let whole = parts[2].split(separator: ".", maxSplits: 1, omittingEmptySubsequences: false)[0]
            guard whole.count == 2, let s = Int(whole), (0..<60).contains(s) else {
                return nil
            }
            second = s
        }
        self.init(hour: hour, minute: minute, second: second)
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        guard let time = LocalTime(text) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "Не время HH:mm[:ss]: \\(text)")
        }
        self = time
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(description)
    }

    var description: String {
        second == 0 ? String(format: "%02d:%02d", hour, minute) : String(format: "%02d:%02d:%02d", hour, minute, second)
    }

    var apiText: String { description }

    /// Компоненты времени для \`Calendar\`.
    var components: DateComponents {
        DateComponents(hour: hour, minute: minute, second: second)
    }

    static func < (lhs: LocalTime, rhs: LocalTime) -> Bool {
        (lhs.hour, lhs.minute, lhs.second) < (rhs.hour, rhs.minute, rhs.second)
    }
}
`;
