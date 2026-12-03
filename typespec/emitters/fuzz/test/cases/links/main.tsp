import "@typespec/http";
import "typespec-fuzz-emitter";

using Http;

@service
@route("/api")
namespace Demo;

@format("uuid") scalar Uuid extends string;
scalar ClientId extends Uuid;
scalar GroupId extends Uuid;
// новый тип id без какой-либо разметки: связи выводятся из extends Uuid
scalar HallId extends Uuid;

model Client { id: ClientId; name: string; groupIds: GroupId[]; }
model ClientList { items: Client[]; total: int32; }
model Hall { id: HallId; }

model EditClientRequest { id: ClientId; name: string; }
model AddToGroupRequest { clientId: ClientId; groupId: GroupId; }
model BookHallRequest { hallId?: HallId | null; uuid: Uuid; }

interface Clients {
  // объект: производитель ClientId (#/id) и GroupId (#/groupIds/0)
  @route("/clients/create") @post create(@bodyRoot body: EditClientRequest): Client;
  // массив в ответе: ClientId из первого элемента
  @route("/clients/list") @get list(): ClientList;
  @route("/clients/edit") @post edit(@bodyRoot body: EditClientRequest): Client;
  @route("/clients/add-to-group") @post addToGroup(@bodyRoot body: AddToGroupRequest): void;
  // id в query
  @route("/clients/detail") @get detail(@query id: ClientId): Client;
}

interface Halls {
  @route("/halls/create") @post create(): Hall;
  // голый Uuid — не id сущности, связи не получает
  @route("/halls/book") @post book(@bodyRoot body: BookHallRequest): void;
}
