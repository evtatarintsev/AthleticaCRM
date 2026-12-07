import "@typespec/http";

using Http;

@service
namespace Demo;

model Note {
  text: string;
}

@route("/notes")
interface ClientNotes {
  @get list(): Note[];
}

@route("/groups")
interface Groups {
  @get list(): string[];
}

// outside any interface: grouped by namespace
@route("/health") @get op health(): string;

namespace Admin {
  @route("/admin/reset") @post op reset(): void;
}
