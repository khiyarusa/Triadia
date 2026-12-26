export interface ViewportBridge {
  focusSelected: () => void;
  frameAll: () => void;
  cancelDrag: () => boolean;
  capture: (clean?: boolean) => string | null;
  isDragging: () => boolean;
}

export const viewportBridge: ViewportBridge = {
  focusSelected: () => {},
  frameAll: () => {},
  cancelDrag: () => false,
  capture: () => null,
  isDragging: () => false
};
