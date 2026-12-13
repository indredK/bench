/** Resolve an operation at an explicit test step without timers or an ES2024 dependency. */
export function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((accept) => {
    resolve = accept
  })
  return { promise, resolve }
}
