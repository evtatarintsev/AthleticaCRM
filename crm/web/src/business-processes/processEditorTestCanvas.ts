import { vi } from "vitest";

/** Даёт React Flow размеры узлов и портов в тестовой среде без расчёта раскладки. */
export function mockProcessEditorCanvas() {
  Object.defineProperty(SVGElement.prototype, "getBBox", {
    configurable: true,
    value: () => new DOMRect(0, 0, 24, 12),
  });
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains("react-flow__handle") ? 12 : 224;
  });
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.classList.contains("react-flow__handle") ? 12 : 96;
  });
  vi.stubGlobal(
    "DOMMatrixReadOnly",
    class {
      readonly m22 = 1;
    },
  );
  vi.stubGlobal(
    "ResizeObserver",
    class implements ResizeObserver {
      readonly callback: ResizeObserverCallback;
      constructor(callback: ResizeObserverCallback) {
        this.callback = callback;
      }
      observe(target: Element) {
        queueMicrotask(() => {
          if (target.isConnected) {
            this.callback(
              [
                {
                  target,
                  contentRect: target.getBoundingClientRect(),
                  contentBoxSize: [],
                  borderBoxSize: [],
                  devicePixelContentBoxSize: [],
                },
              ],
              this,
            );
          }
        });
      }
      readonly unobserve = vi.fn<ResizeObserver["unobserve"]>();
      readonly disconnect = vi.fn<ResizeObserver["disconnect"]>();
    },
  );
}
