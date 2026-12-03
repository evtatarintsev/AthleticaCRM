import "@typespec/http";

using Http;

@service
@route("/api")
namespace Demo;

model ClientJwt is BearerAuth;

model StaffJwt is BearerAuth;

model Profile {
  name: string;
}

namespace Staff {
  @useAuth(StaffJwt)
  @route("/ping") @get op ping(@query limit?: int32 = 50): void;
}

namespace Cabinet {
  @useAuth(ClientJwt)
  interface Me {
    @route("/me") @get profile(): Profile;
    @route("/terms") @useAuth(NoAuth) @get terms(): string;
  }
}
