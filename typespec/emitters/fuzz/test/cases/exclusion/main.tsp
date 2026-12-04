import "@typespec/http";
import "typespec-fuzz-emitter";

using Http;
using TypeSpec.Fuzz;

@service
@route("/api")
namespace Demo;

// исключённая операция и исключённый interface пропадают из документа, остальные остаются
interface Notes {
  @route("/notes/list") @get list(): string[];
  @route("/notes/purge") @noFuzz("удаляет все заметки прогона") @post purge(): void;
}

@noFuzz("внешняя интеграция")
interface Payments {
  @route("/payments/create") @post create(): void;
}
