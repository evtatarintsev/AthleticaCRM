import "../dist/src/index.js";

namespace TypeSpec.Axum;

using TypeSpec.Reflection;

/**
 * Bind a type to an existing Rust type. The type is not generated; references use `path` with a `use`.
 * Query and path values of the type are decoded by its serde implementation.
 * @param path Rust path of the type, e.g. "athletica_core::ids::ClientId".
 */
extern dec rustType(target: Scalar | Model | Enum | Union, path: valueof string);

/** Читает модели как JSON-объекты с известными полями, а их перечисления — как строки. */
extern dec strictJson(target: Model);
