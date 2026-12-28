export interface ViewportBridge {
  focusSelected: () => void;
  frameAll: () => void;
  cancelDrag: () => boolean;
  capture: (clean?: boolean) => string | null;
  isDragging: () => boolean;
  setCutsceneCamera: (position: [number, number, number], target: [number, number, number], fov: number) => void;
}

export const viewportBridge: ViewportBridge = {
  focusSelected: () => {},
  frameAll: () => {},
  cancelDrag: () => false,
  capture: () => null,
  isDragging: () => false,
  setCutsceneCamera: () => {}
};
