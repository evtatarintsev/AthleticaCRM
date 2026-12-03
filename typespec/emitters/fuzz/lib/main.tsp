import "../dist/src/index.js";

namespace TypeSpec.Fuzz;

using TypeSpec.Reflection;

/**
 * Exclude an operation (or every operation of an interface) from the fuzzer's OpenAPI document.
 * @param reason Why the operation must not be fuzzed; required and non-blank.
 */
extern dec noFuzz(target: Operation | Interface, reason: valueof string);
