export const $decorators = {
  "TypeSpec.Contract": {
    recordKey(context, property, key) {
      context.program.stateMap(Symbol.for("TypeSpec.Contract.recordKey")).set(property, key);
    },
  },
};
