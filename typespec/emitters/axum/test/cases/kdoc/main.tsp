import "@typespec/http";

using Http;

/** Clients API. */
@service
namespace Demo;

/**
 * A client of the club.
 * Archived clients are hidden from lists.
 */
model Client {
  /** Full name. */
  name: string;

  @doc("Comment with */ inside")
  note?: string;
}

/** Client level. */
enum Level {
  /** Beginner. */
  LOW,
  HIGH,
}

/** Client operations. */
@route("/clients")
interface Clients {
  /** Lists active clients. */
  @get list(@query level?: Level): Client[];
}
