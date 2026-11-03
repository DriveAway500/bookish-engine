/**
 * Tiny registry that lets stores take part in project close without importing each other
 * (keeps the store graph acyclic).
 */
type Fn = () => void | Promise<void>;
const before = new Set<Fn>();
const resets = new Set<Fn>();

export const onBeforeProjectClose = (fn: Fn) => { before.add(fn); };
export const onProjectClosed = (fn: Fn) => { resets.add(fn); };
export const runBeforeClose = async () => { for (const fn of before) await fn(); };
export const runClosed = async () => { for (const fn of resets) await fn(); };
