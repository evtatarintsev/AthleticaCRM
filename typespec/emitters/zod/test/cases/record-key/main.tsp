import "@typespec/http";
import "./contracts.tsp";

using Http;
using TypeSpec.Contract;

@service
namespace Demo;

@format("uuid") scalar NodeId extends string;

model Layout {
  @recordKey(NodeId)
  positions: Record<int32>;

  @recordKey(NodeId)
  overrides: Record<int32> | null;
}

@route("/layout") @get op layout(): Layout;
