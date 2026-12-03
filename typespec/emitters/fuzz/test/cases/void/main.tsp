import "@typespec/http";

using Http;

@service
@route("/api")
namespace Demo;

// void-ответ сервер отдаёт как 200 и {} (options.json), явный @statusCode остаётся как есть
@route("/ping") @post op ping(): void;
@route("/created") @post op created(): { @statusCode statusCode: 201 };
