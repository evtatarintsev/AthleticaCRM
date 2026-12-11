import "typespec-axum-emitter";

@service
namespace Demo;

model Pet {
  id: int64;
  name: string;
  tag?: string;
  nickname: string | null;
  tags: string[];
  attributes: Record<int32>;
}

model Dog extends Pet {
  breed: string;
}

enum Status { queued, ready }

@TypeSpec.Axum.strictJson
model Versioned {
  schemaVersion: 1;
  count: uint32;
  pet: Pet;
  status: Status;
  optionalStatus?: Status | null;
  nullableStatus: Status | null;
}
