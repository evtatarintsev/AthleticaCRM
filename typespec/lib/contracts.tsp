import "./contracts.js";

namespace TypeSpec.Contract;

using TypeSpec.Reflection;

/** Задаёт строковый тип ключей Record в публичном JSON. */
extern dec recordKey(target: ModelProperty, key: Scalar);
