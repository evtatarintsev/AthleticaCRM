import "@typespec/http";

using Http;

@service
@route("/api")
namespace Demo;

model Ping {
  at: utcDateTime;
}

model Shared {
  id: string;
}

namespace Crm {
  interface Admin {
    @route("/admin/ping") @get ping(): Ping;
    @route("/admin/shared") @get shared(): Shared;
  }
}

namespace Cabinet {
  @route("/cabinet/shared") @get op shared(): Shared;
}
