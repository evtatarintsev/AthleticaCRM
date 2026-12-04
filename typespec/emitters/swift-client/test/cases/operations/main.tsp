import "@typespec/http";

using Http;

@service
@route("/api")
@useAuth(BearerAuth)
namespace Demo;

@format("uuid") scalar Uuid extends string;
scalar OrgId extends Uuid;
scalar Day extends plainDate;

model ErrorResponse {
  code: string;
  message: string;
}

@error
model BadRequest {
  @statusCode statusCode: 400;
  @bodyRoot body: ErrorResponse;
}

@error
model Unauthorized {
  @statusCode statusCode: 401;
  @header contentType: "text/plain";
  @body body: string;
}

model Week {
  start: Day;
}

model ConnectRequest {
  orgId: OrgId;
}

model Tokens {
  accessToken: string;
}

namespace Cabinet {
  interface Items {
    // query: обязательные и необязательный параметр
    @route("/items/week") @get week(@query orgId: OrgId, @query count: int32, @query weekOf?: Day | null): Week | BadRequest | Unauthorized;

    // JSON-тело и void
    @route("/items/connect") @post connect(@bodyRoot body: ConnectRequest): void | BadRequest | Unauthorized;

    // multipart: поля и файл
    @route("/items/upload") @post upload(
      @header contentType: "multipart/form-data",
      @multipartBody body: {
        orgId: HttpPart<OrgId>;
        note: HttpPart<string>;
        size: HttpPart<int32>;
        file: HttpPart<File>;
      },
    ): void | BadRequest | Unauthorized;
  }

  interface Auth {
    // без токена: запрос не несёт токен и 401 на нём не обновляет сеанс
    @route("/auth/login") @useAuth(NoAuth) @post login(@bodyRoot body: ConnectRequest): Tokens | BadRequest;

    @route("/auth/policy") @useAuth(NoAuth) @get policy(): Tokens | BadRequest;
  }
}
