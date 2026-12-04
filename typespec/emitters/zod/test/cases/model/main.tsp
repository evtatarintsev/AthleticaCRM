import "@typespec/http";

using Http;

@service
@route("/api")
namespace Demo;

model ErrorResponse {
  code: string;
}

@error
model BadRequest {
  @statusCode statusCode: 400;
  @bodyRoot body: ErrorResponse;
}

// форматы и ограничения: Uuid и Note встраиваются, остальные scalar'ы — брендированные схемы
@format("uuid") scalar Uuid extends string;
scalar ItemId extends Uuid;
scalar Day extends plainDate;
scalar At extends utcDateTime;
@pattern("^[a-z/]+$") scalar Slug extends string;
@maxLength(10) scalar Note extends string;
@minValue(1) @maxValue(5) scalar Stars extends int32;

enum Status { ACTIVE, ARCHIVED }

enum Period {
  LAST_MONTH: "last-month",
  LAST_30_DAYS: "30d",
}

model Tag {
  name: string;
  color?: string;
}

model ChangeSms {
  type: "sms";
  phone: string;
}

model ChangeOff {
  type: "off";
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union Change {
  sms: ChangeSms,
  off: ChangeOff,
}

model Item {
  id: ItemId;
  ref: Uuid | null;
  slug: Slug;
  note: Note;
  stars: Stars;
  count: int64;
  ratio: float64;
  day: Day;
  at: At;
  time: plainTime;
  status: Status;
  tags: Tag[];
  labels: Record<string>;
  change: Change;
  payload: unknown;
}

model ItemList {
  items: Item[];
}

model ItemQuery {
  status?: Status;
  period?: Period | null;
  limit?: int32;
}

// Tag есть и в запросе, и в ответе: поле со значением по умолчанию даёт вторую схему TagInput
model SaveItem {
  id: ItemId;
  tags?: Tag[];
  change: Change;
}

@route("/items/list") @post op list(@bodyRoot body: ItemQuery): ItemList | BadRequest;
@route("/items/detail") @get op detail(@query id: ItemId, @query day?: Day | null): Item | BadRequest;
@route("/items/save") @post op save(@bodyRoot body: SaveItem): void | BadRequest;
@route("/items/{id}/archive") @post op archive(@path id: string): void | BadRequest;
@route("/items/export") @post op export(): { @header contentType: "application/octet-stream"; @body body: bytes } | BadRequest;
@route("/items/upload") @post op upload(@header contentType: "multipart/form-data", @multipartBody body: { itemId: HttpPart<ItemId>; note?: HttpPart<string>; file: HttpPart<File> }): Item | BadRequest;
