import "../dist/src/index.js";

namespace TypeSpec.Ktor;

using TypeSpec.Reflection;

/**
 * Bind a type to an existing Kotlin class. The type is not generated; references use `fqn` with an import.
 * Query, path and header values of the type are decoded by its serializer.
 * @param fqn Fully qualified Kotlin class name, e.g. "com.example.ids.ClientId".
 */
extern dec kotlinType(target: Scalar | Model | Enum | Union, fqn: valueof string);
