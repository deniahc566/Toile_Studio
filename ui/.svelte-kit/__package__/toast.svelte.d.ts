/**
 * Messages that come and go at the bottom of the window. Show them with `toast()`; render them
 * once with <Toaster /> (ToileProvider does this). Danger messages stay until the person closes them.
 */
export type ToastTone = 'info' | 'success' | 'warning' | 'danger';
export interface ToastAction {
    label: string;
    run: () => void;
}
export interface ToastOptions {
    tone?: ToastTone;
    action?: ToastAction;
    /** Milliseconds before the message goes. 0 keeps it. Default: 5000, or 0 for danger. */
    duration?: number;
}
export interface ToastItem {
    id: number;
    text: string;
    tone: ToastTone;
    action?: ToastAction;
    duration: number;
}
export declare const MAX_TOASTS = 3;
export declare class ToastQueue {
    #private;
    items: ToastItem[];
    show(text: string, options?: ToastOptions): number;
    dismiss(id: number): void;
    clear(): void;
    /** Stops the countdown while the pointer or focus is on the message. */
    pause(id: number): void;
    resume(id: number): void;
}
export declare const toasts: ToastQueue;
/** Shows a message. Write it in STE: "Toile saved the pattern as tee-v3.dxf." */
export declare function toast(text: string, options?: ToastOptions): number;
