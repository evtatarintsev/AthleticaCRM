import "@typespec/http";
import "typespec-axum-emitter";

using Http;
using TypeSpec.Axum;

@service
namespace Demo;

@format("uuid") scalar ClientId extends string;

enum Level { LOW, HIGH }

model Money {
  minorUnits: int64;
}

model Client {
  id: ClientId;
  manager: ClientId | null;
  balance: Money;
  level: Level;
}

model Sms {
  type: "sms";
  phone: string;
}

model Off {
  type: "off";
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "type" })
union Channel {
  sms: Sms,
  off: Off,
}

model Circle {
  kind: "circle";
  radius: int32;
}

model Square {
  kind: "square";
  side: int32;
}

@discriminated(#{ envelope: "none", discriminatorPropertyName: "kind" })
union Shape {
  circle: Circle,
  square: Square,
}

model Drawing {
  shapes: Shape[];
}

@route("/drawings") @post op draw(@body drawing: Drawing): void;
@route("/clients/{id}") @get op getClient(@path id: ClientId, @query level?: Level, @header("x-manager") manager?: ClientId): Client;
@route("/channels") @post op setChannel(@body channel: Channel): void;

// bindings live apart from the spec, as in an application's own file
@@rustType(ClientId, "example::ids::ClientId");
@@rustType(Money, "example::money::Money");
@@rustType(Level, "example::Level");
@@rustType(Off, "example::channels::Off");
@@rustType(Shape, "example::shapes::Shape");
