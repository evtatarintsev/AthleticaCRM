import "@typespec/http";

using Http;

@service
namespace Demo;

model Pet {
  name: string;
}

@route("/pets") @get op listPets(): Pet[];
