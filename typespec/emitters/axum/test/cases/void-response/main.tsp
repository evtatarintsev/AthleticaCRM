import "@typespec/http";

using Http;

@service
namespace Demo;

@error
model BadRequest {
  @statusCode statusCode: 400;
}

// void: status and body from the options
@route("/logout") @post op logout(): void | BadRequest;

// explicit @statusCode without a body: status from the spec
@route("/jobs") @post op startJob(): { @statusCode _: 202 } | BadRequest;
