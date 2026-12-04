import "@typespec/http";

using Http;

@service
@route("/api")
namespace Demo;

// Uuid — формат строки, ItemId над ним — свой тип; дата, время и момент — типы kotlinx-datetime и kotlin.time
@format("uuid") scalar Uuid extends string;
scalar ItemId extends Uuid;
scalar Day extends plainDate;
scalar At extends offsetDateTime;
@maxLength(10) scalar Note extends string;
@pattern("^[a-z]+$") scalar Slug extends string;

enum Currency { RUB, USD }

enum Period {
  LAST_MONTH: "last-month",
  LAST_30_DAYS: "30d",
}

/** Сумма в минорных единицах. */
model Money {
  minorUnits: int64;
  currency: Currency;
}

model StateExpired {
  type: "expired";
  until: Day;
}

model StateMissing {
  type: "missing";
}

/** Состояние элемента. */
@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union State {
  expired: StateExpired,
  missing: StateMissing,
}

model Tag {
  name: string;
  color?: string;
}

model Item {
  /** Идентификатор. */
  id: ItemId;
  ref: Uuid | null;
  note: Note;
  slug: Slug;
  count: int32;
  total: int64;
  ratio: float64;
  done: boolean;
  day: Day;
  at: At;
  time: plainTime;
  price: Money;
  state: State;
  period: Period | null;
  tags: Tag[];
  labels: Record<string>;
  limit?: int32 = 20;
  title?: string | null = null;
  kind?: Period = Period.LAST_MONTH;
}

// не достижим из операций Cabinet — в контракт не попадает
model CrmOnly {
  secret: string;
}

namespace Cabinet {
  @route("/items/detail") @get op detail(@query id: ItemId): Item;
}

namespace Crm {
  @route("/crm/only") @get op only(): CrmOnly;
}
