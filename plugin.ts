import { plugin } from 'bun'

plugin({
  name: 'wasm-pack-bun-loader',
  setup(build) {
    build.onLoad({ filter: /_bg\.wasm$/ }, async ({ path }) => {
      const jsPath = `${path.slice(0, -5)}.js`
      const glue = await import(jsPath)
      const wasmModule = await WebAssembly.compile(
        await Bun.file(path).arrayBuffer(),
      )
      // Hand the module every import it declares from the glue file, so the
      // loader does not depend on wasm-bindgen's generated import names.
      const imports: WebAssembly.Imports = {}
      for (const { module: from, name } of WebAssembly.Module.imports(
        wasmModule,
      )) {
        imports[from] ??= {}
        imports[from][name] = glue[name]
      }
      const instance = await WebAssembly.instantiate(wasmModule, imports)

      return {
        exports: Object.fromEntries(Object.entries(instance.exports)),
        loader: 'object',
      }
    })
  },
})
