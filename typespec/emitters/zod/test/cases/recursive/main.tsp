import "@typespec/http";
using Http;

model All {
  type: "all";
  conditions: Condition[];
}

model Compare {
  type: "compare";
  value?: uint32 | null;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union Condition {
  all: All,
  compare: Compare,
}

@route("/condition") @post op exchange(@body body: Condition): Condition;
