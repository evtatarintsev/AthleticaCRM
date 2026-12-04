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

export interface KotlinClientEmitterOptions {
  // operations of these namespaces (an operation's interface namespace or its own) go to <Namespace>Api; unset: all
  namespaces?: string[];
  package?: string;
  // relative to the emitter output dir, or absolute
  "output-dir"?: string;
  // stripped from operation paths: they are resolved against the base URL of the client
  "path-prefix"?: string;
}

export const $lib = createTypeSpecLibrary({
  name: "typespec-kotlin-client-emitter",
  diagnostics: {
    unsupported: {
      severity: "error",
      messages: { default: paramMessage`Not supported by the kotlin-client emitter yet: ${"what"}` },
    },
  },
  emitter: {
    options: {
      type: "object",
      additionalProperties: false,
      properties: {
        namespaces: { type: "array", items: { type: "string" }, nullable: true },
        package: { type: "string", nullable: true },
        "output-dir": { type: "string", nullable: true },
        "path-prefix": { type: "string", nullable: true },
      },
    } as JSONSchemaType<KotlinClientEmitterOptions>,
  },
});

const stdScalars: Record<string, { kt: string; import?: string }> = {
  string: { kt: "String" },
  boolean: { kt: "Boolean" },
  int8: { kt: "Int" },
  int16: { kt: "Int" },
  int32: { kt: "Int" },
  int64: { kt: "Long" },
  float32: { kt: "Float" },
  float64: { kt: "Double" },
  plainDate: { kt: "LocalDate", import: "kotlinx.datetime.LocalDate" },
  plainTime: { kt: "LocalTime", import: "kotlinx.datetime.LocalTime" },
  // shortcut: offsetDateTime maps to Instant and drops the offset, as the server models do
  offsetDateTime: { kt: "Instant", import: "kotlin.time.Instant" },
  utcDateTime: { kt: "Instant", import: "kotlin.time.Instant" },
};

const keywords = new Set(
  "as break class continue do else false for fun if in interface is null object package return super this throw true try typealias typeof val var when while".split(" "),
);
const identifier = /^[A-Za-z_][A-Za-z0-9_]*$/;
const id = (name: string) => (keywords.has(name) ? `\`${name}\`` : name);
const header = "// Сгенерировано эмиттером typespec-kotlin-client-emitter из спеки typespec/main.tsp.\n// Не редактировать вручную: после изменения спеки выполните `mise run generate`.\n\n";

export async function $onEmit(context: EmitContext<KotlinClientEmitterOptions>) {
  const { program, options } = context;
  const unsupported = (what: string, target: DiagnosticTarget) =>
    $lib.reportDiagnostic(program, { code: "unsupported", format: { what }, target });

  // imports of the file being printed
  let used = new Set<string>();
  // named types the printed code refers to; each is printed into Models.kt
  const reached = new Set<Model | Enum | Union | Scalar>();

  const isStd = (scalar: Scalar) => scalar.namespace?.name === "TypeSpec";

  function stdOf(scalar: Scalar): Scalar | undefined {
    for (let s: Scalar | undefined = scalar; s; s = s.baseScalar) if (isStd(s)) return s;
    return undefined;
  }

  // a scalar declared over another declared scalar (`ClientId extends Uuid`) is a nominal id, a value class;
  // a constraint, a pattern or a temporal base only describe the value, it maps to the Kotlin type of its base
  function isNominal(scalar: Scalar): boolean {
    if (isStd(scalar) || !scalar.baseScalar || isStd(scalar.baseScalar)) return false;
    const constrained = [getMinLength, getMaxLength, getMinValue, getMaxValue].some((get) => get(program, scalar) !== undefined);
    const std = stdOf(scalar);
    return !constrained && !getPattern(program, scalar) && !!std && !stdScalars[std.name]?.import;
  }

  function scalarType(scalar: Scalar, target: DiagnosticTarget): string {
    const std = stdOf(scalar);
    const info = std && stdScalars[std.name];
    if (!info) {
      unsupported(`scalar ${scalar.name}`, target);
      return "Any";
    }
    if (isNominal(scalar)) {
      reached.add(scalar);
      return id(scalar.name);
    }
    if (info.import) used.add(info.import);
    return info.kt;
  }

  function nonNull(type: Type): Type {
    if (type.kind !== "Union" || type.name) return type;
    const variants = [...type.variants.values()].map((v) => v.type).filter((t) => !isNullType(t));
    return variants.length === 1 ? variants[0] : type;
  }

  function kotlinType(type: Type, target: DiagnosticTarget): string {
    switch (type.kind) {
      case "Scalar":
        return scalarType(type, target);
      case "Model":
        if (isArrayModelType(type)) return `List<${kotlinType(type.indexer.value, target)}>`;
        if (isRecordModelType(type)) return `Map<String, ${kotlinType(type.indexer.value, target)}>`;
        if (!type.name) {
          unsupported("anonymous model, declare a named model", target);
          return "Any";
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
        if (inner !== type && type.variants.size === 2) return `${kotlinType(inner, target)}?`;
        unsupported("anonymous union other than `T | null`, declare a named union", target);
        return "Any";
      }
      default:
        unsupported(`type kind ${type.kind}`, target);
        return "Any";
    }
  }

  function kdoc(type: Type, indent = ""): string {
    const doc = getDoc(program, type)?.replaceAll("*/", "*\\/");
    if (!doc) return "";
    const lines = doc.split("\n");
    if (lines.length === 1) return `${indent}/** ${doc} */\n`;
    return `${indent}/**\n${lines.map((l) => `${indent} *${l ? ` ${l}` : ""}\n`).join("")}${indent} */\n`;
  }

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
        if (t.kind === "Scalar" && isNominal(t)) unsupported("default value of a nominal scalar", target);
        return kt === "Long" ? `${n}L` : kt === "Float" ? `${n}f` : kt === "Double" && !n.includes(".") ? `${n}.0` : n;
      }
      case "EnumValue":
        return `${kotlinType(t, target)}.${id(value.value.name)}`;
      default:
        unsupported(`default value of kind ${value.valueKind}`, target);
        return "null";
    }
  }

  function fieldName(name: string, target: DiagnosticTarget): string {
    if (!identifier.test(name)) unsupported(`name ${name} that is not a Kotlin identifier`, target);
    return id(name);
  }

  // ---- operations -> <Namespace>Api.kt ----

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

  const pkg = options.package ?? "";
  const pkgLine = pkg ? `package ${pkg}\n\n` : "";
  const importLines = (always: string[]) =>
    [...new Set([...always, ...used])]
      .sort()
      .map((i) => `import ${i}\n`)
      .join("");

  const files: Record<string, string> = {};
  for (const [group, ops] of groups) {
    used = new Set();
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
    files[`${group}Api.kt`] = `${header}${pkgLine}${importLines([
      "io.ktor.client.HttpClient",
      "io.ktor.client.request.*",
      "io.ktor.http.*",
    ])}
/** Клиентский API ${group}: метод на операцию спеки, ошибки — значения [ApiError]. */
interface ${api} {
${methods.join("\n")}}

/** [${api}] поверх Ktor: базовый адрес, JSON и токен доступа настраивает [client]. */
class Ktor${api}(
    private val client: HttpClient,
) : ${api} {
${impls.join("\n")}}
`;
  }

  // HttpRequestBuilder statements for an anonymous operation: no token, no refresh on its 401
  function authLines(op: HttpOperation): string[] {
    const auth = getAuthenticationForOperation(program, op.operation);
    const anonymous = !!auth && auth.options.every((o) => o.schemes.every((s) => s.type === "noAuth"));
    if (auth && !anonymous && auth.options.some((o) => o.schemes.some((s) => s.type === "noAuth")))
      unsupported("optional auth (a scheme together with NoAuth)", op.operation);
    if (!anonymous) return [];
    // the attribute markAsRefreshTokenRequest() sets: Auth neither adds the token nor refreshes on 401
    used.add("io.ktor.client.plugins.auth.AuthCircuitBreaker");
    return ["attributes.put(AuthCircuitBreaker, Unit)"];
  }

  // String form of a query parameter or form field value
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
    const lines: string[] = [];
    const formLines: string[] = [];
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
        args.push(`${p}: ${kotlinType(nonNull(prop.type), prop)}${nullable ? "? = null" : ""}`);
        lines.push(`parameter("${http.name}", ${textValue(prop.type, prop, p, nullable)})`);
      } else if (body?.property === prop && body.bodyKind === "multipart") {
        if (op.verb !== "post") unsupported("multipart body of a method other than POST", operation);
        if (body.multipartKind !== "model" || isRecordModelType(body.type)) {
          unsupported("multipart body other than a model of named parts", operation);
          continue;
        }
        used.add("io.ktor.client.request.forms.*");
        for (const part of body.parts) {
          const partName = fieldName(part.name ?? "", part.property);
          if (part.multi || part.optional) unsupported("multipart part that is optional or has several values", part.property);
          if (part.body.bodyKind === "file") {
            args.push(`${partName}: UploadFile`);
            formLines.push(`appendFile("${part.name}", ${partName})`);
          } else {
            const kt = kotlinType(part.body.type, part.property);
            args.push(`${partName}: ${kt}`);
            const text = textValue(part.body.type, part.property, partName, false);
            formLines.push(`append("${part.name}", ${text === partName && kt !== "String" ? `${text}.toString()` : text})`);
          }
        }
      } else if (body?.property === prop) {
        args.push(`${p}: ${kotlinType(prop.type, prop)}`);
        lines.push("contentType(ContentType.Application.Json)", `setBody(${p})`);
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
    let ret = "Unit";
    if (resBody) {
      if (resBody.bodyKind !== "single") unsupported(`${resBody.bodyKind} response body`, operation);
      else ret = kotlinType(resBody.type, operation);
    }
    const auth = authLines(op);
    const signature = `suspend fun ${name}(${args.join(", ")}): ApiResult<${ret}>`;
    const method = `${kdoc(operation, "    ")}    ${signature}\n`;

    const ind = (n: number) => " ".repeat(n);
    const block = (stmts: string[], depth: number) => (stmts.length ? ` {\n${stmts.map((s) => `${ind(depth + 4)}${s}\n`).join("")}${ind(depth)}}` : "");
    const send = formLines.length
      ? `client.submitFormWithBinaryData(\n${ind(16)}"${path}",\n${ind(16)}formData${block(formLines, 16)},\n${ind(12)})${block([...auth, ...lines], 12)}`
      : `client.${op.verb}("${path}")${block([...auth, ...lines], 12)}`;
    const helper = ret === "Unit" ? "apiUnit" : `apiJson<${ret}>`;
    const impl = `    override suspend fun ${name}(${args.map((a) => a.replace(/ = null$/, "")).join(", ")}): ApiResult<${ret}> =\n        ${helper}("${path}") {\n            ${send}\n        }\n`;
    return [method, impl];
  }

  // ---- Models.kt: the types reached from operations, and the types they reach ----

  // model -> discriminated unions it is a variant of; kotlinx writes the discriminator itself
  const variantOf = new Map<Model, { union: string; tag: string; discriminator: string }>();

  function printModel(model: Model): string {
    const parent = variantOf.get(model);
    const props = (m: Model): ModelProperty[] => [...(m.baseModel ? props(m.baseModel) : []), ...m.properties.values()];
    const fields = props(model)
      .filter((p) => p.name !== parent?.discriminator)
      .map((p) => {
        let type = kotlinType(p.type, p);
        const def = p.defaultValue ? kotlinValue(p.defaultValue, p.type, p) : undefined;
        if (p.optional && !def && !type.endsWith("?")) type += "?";
        const init = def ? ` = ${def}` : p.optional ? " = null" : "";
        return `${kdoc(p, "    ")}    val ${fieldName(p.name, p)}: ${type}${init},\n`;
      });
    const tag = parent ? `@SerialName("${parent.tag}")\n` : "";
    const supers = parent ? ` : ${id(parent.union)}` : "";
    // data classes need at least one field; a variant carrying only its discriminator becomes an object
    const decl = fields.length ? `data class ${id(model.name)}(\n${fields.join("")})` : `data object ${id(model.name)}`;
    return `${kdoc(model)}@Serializable\n${tag}${decl}${supers}\n`;
  }

  function printEnum(e: Enum): string {
    const members = [...e.members.values()].map((m) => {
      if (typeof m.value === "number") unsupported("numeric enum values", m);
      return `${kdoc(m, "    ")}    @SerialName("${m.value ?? m.name}")\n    ${id(m.name)},\n`;
    });
    return `${kdoc(e)}@Serializable\nenum class ${id(e.name)} {\n${members.join("")}}\n`;
  }

  function printUnion(u: Union): string {
    const [disc] = getDiscriminatedUnion(program, u);
    if (!disc) return "";
    if (disc.options.envelope !== "none") unsupported("discriminated unions with an envelope", u);
    const discriminator = disc.options.discriminatorPropertyName;
    for (const [tag, type] of disc.variants) {
      if (type.kind !== "Model" || !type.name) {
        unsupported("discriminated union variants that are not named models", u);
        continue;
      }
      if (variantOf.has(type)) unsupported(`model ${type.name} in several discriminated unions`, type);
      variantOf.set(type, { union: u.name!, tag, discriminator });
      reached.add(type);
    }
    used.add("kotlinx.serialization.json.JsonClassDiscriminator");
    return `${kdoc(u)}@OptIn(ExperimentalSerializationApi::class)\n@Serializable\n@JsonClassDiscriminator("${discriminator}")\nsealed interface ${id(u.name!)}\n`;
  }

  function printScalar(s: Scalar): string {
    return `${kdoc(s)}@Serializable\n@JvmInline\nvalue class ${id(s.name)}(\n    val value: ${stdScalars[stdOf(s)!.name].kt},\n)\n`;
  }

  if (groups.size) {
    used = new Set();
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
    // a variant printed before its union (reached from a field first) is printed again with its parent
    for (const model of variantOf.keys()) printed.set(model, { name: model.name, code: printModel(model) });
    const defs = [...printed.values()].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
    files["Models.kt"] = `${header}${pkgLine}${importLines(["kotlinx.serialization.*"])}${defs.map((d) => `\n${d.code}`).join("")}`;
    files["ApiResult.kt"] = `${header}${pkgLine}${runtime}`;
  }

  if (program.compilerOptions.noEmit) return;
  const outputDir = resolvePath(context.emitterOutputDir, options["output-dir"] ?? ".");
  for (const [path, content] of Object.entries(files)) {
    await emitFile(program, { path: resolvePath(outputDir, path), content });
  }
}

// shared by every generated client: results, errors and the HTTP helpers its methods call
const runtime = `import io.ktor.client.call.NoTransformationFoundException
import io.ktor.client.call.body
import io.ktor.client.request.forms.ChannelProvider
import io.ktor.client.request.forms.FormBuilder
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.Headers
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.isSuccess
import io.ktor.serialization.ContentConvertException
import io.ktor.utils.io.ByteReadChannel
import java.io.IOException
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** Результат вызова API: значение или ошибка. Ошибки — значения, а не исключения. */
sealed interface ApiResult<out T> {
    /** Успешный ответ со значением [value]. */
    data class Success<out T>(
        val value: T,
    ) : ApiResult<T>

    /** Неуспешный вызов с ошибкой [error]. */
    data class Failure(
        val error: ApiError,
    ) : ApiResult<Nothing>
}

/** Ошибка вызова API; места обработки разбирают варианты исчерпывающим \`when\`. */
sealed interface ApiError {
    /** Сервер отклонил запрос (4xx) с кодом [status]: [code] и [message] из \`ErrorResponse\`, пустые без него. */
    data class Business(
        val status: Int,
        val code: String,
        val message: String,
    ) : ApiError

    /** Нет действующего сеанса: 401, и обновить сеанс не удалось. */
    data object Unauthenticated : ApiError

    /** Сеть недоступна или сервер ответил 5xx. */
    data object Unavailable : ApiError

    /** Ответ эндпоинта [endpoint] не совпал с контрактом: [details]. */
    data class Contract(
        val endpoint: String,
        val details: String,
    ) : ApiError
}

/** Файл multipart-части с именем [fileName] и типом [contentType]; [open] открывает поток, файл не читается в память целиком. */
class UploadFile(
    val fileName: String,
    val contentType: ContentType,
    val size: Long?,
    val open: () -> ByteReadChannel,
)

/** Добавляет в форму часть-файл [file] под именем [key]. */
internal fun FormBuilder.appendFile(
    key: String,
    file: UploadFile,
) {
    val headers =
        Headers.build {
            append(HttpHeaders.ContentType, file.contentType.toString())
            append(HttpHeaders.ContentDisposition, "filename=\\"\${file.fileName.replace("\\"", "")}\\"")
        }
    append(key, ChannelProvider(file.size, file.open), headers)
}

/** Ответ [send] эндпоинта [endpoint] с JSON-телом типа [T]. */
internal suspend inline fun <reified T> apiJson(
    endpoint: String,
    send: () -> HttpResponse,
): ApiResult<T> {
    val response =
        try {
            send()
        } catch (e: IOException) {
            return ApiResult.Failure(ApiError.Unavailable)
        }
    if (!response.status.isSuccess()) {
        return ApiResult.Failure(failure(response))
    }
    return try {
        ApiResult.Success(response.body<T>())
    } catch (e: ContentConvertException) {
        ApiResult.Failure(ApiError.Contract(endpoint, e.message.orEmpty()))
    } catch (e: SerializationException) {
        ApiResult.Failure(ApiError.Contract(endpoint, e.message.orEmpty()))
    } catch (e: NoTransformationFoundException) {
        ApiResult.Failure(ApiError.Contract(endpoint, e.message.orEmpty()))
    } catch (e: IOException) {
        ApiResult.Failure(ApiError.Unavailable)
    }
}

/** Ответ [send] эндпоинта без тела ответа. */
@Suppress("UNUSED_PARAMETER")
internal suspend inline fun apiUnit(
    endpoint: String,
    send: () -> HttpResponse,
): ApiResult<Unit> {
    val response =
        try {
            send()
        } catch (e: IOException) {
            return ApiResult.Failure(ApiError.Unavailable)
        }
    return if (response.status.isSuccess()) ApiResult.Success(Unit) else ApiResult.Failure(failure(response))
}

/** Ошибка по неуспешному ответу [response]. */
internal suspend fun failure(response: HttpResponse): ApiError {
    if (response.status == HttpStatusCode.Unauthorized) {
        return ApiError.Unauthenticated
    }
    if (response.status.value !in 400..499) {
        return ApiError.Unavailable
    }
    val body =
        try {
            Json.parseToJsonElement(response.bodyAsText()) as? JsonObject
        } catch (e: SerializationException) {
            null
        } catch (e: IOException) {
            null
        }
    val text = { key: String -> (body?.get(key) as? JsonPrimitive)?.contentOrNull.orEmpty() }
    return ApiError.Business(response.status.value, text("code"), text("message"))
}
`;
