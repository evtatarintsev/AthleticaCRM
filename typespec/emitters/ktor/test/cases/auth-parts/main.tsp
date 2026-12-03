import "@typespec/http";

using Http;

@service
@route("/api")
namespace Demo;

model ClientJwt is BearerAuth;

model Profile {
  name: string;
}

namespace Staff {
  @route("/ping") @get op ping(): void;
}

namespace Cabinet {
  @useAuth(ClientJwt)
  interface Me {
    @route("/me") @get profile(): Profile;
    @route("/terms") @useAuth(NoAuth) @get terms(): string;
  }
}
