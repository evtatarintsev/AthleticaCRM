import "@typespec/http";

using Http;

@service
namespace Demo;

model Pet {
  id: int64;
  name: string;
}

@route("/pets")
interface Pets {
  @get list(@query limit?: int32): Pet[];
  @get @route("{id}") read(@path id: int64, @header("x-trace-id") traceId: string): Pet;
  @post create(@body pet: Pet): Pet;
  @delete @route("{id}") delete(@path id: int64): void;
}

@route("/goods")
interface Smth {
  @get list(@query limit?: int32): Good[];
}

model Good {
  sku: string;
}
