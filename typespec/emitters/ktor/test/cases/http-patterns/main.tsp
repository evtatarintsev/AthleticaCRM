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

scalar Day extends plainDate;

enum Filter { ALL, UNREAD }

model Event {
  day: Day;
  at: utcDateTime;
  time: plainTime;
  payload: unknown;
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

namespace Crm {
  @route("/events") @get op events(@query filter?: Filter, @query since?: Day | null): Event[] | BadRequest;
  @route("/events") @post op addEvent(@bodyRoot body: Event): { @statusCode _: 201; @body body: Event } | BadRequest;
  @route("/change") @post op change(@bodyRoot body: Change): void | BadRequest;
  @route("/export") @post op export(): { @header contentType: "application/octet-stream"; @body body: bytes } | BadRequest;
  @route("/report") @post op report(): { @header contentType: "text/csv" | "application/pdf"; @body body: bytes } | BadRequest;
  @route("/upload") @post op upload(@header contentType: "multipart/form-data", @multipartBody body: Record<HttpPart<File>>): Event | BadRequest;
}
