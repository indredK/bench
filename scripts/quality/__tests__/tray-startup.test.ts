import { readFileSync } from "node:fs"
import { expect, test } from "vitest"

test("macOS launches as an agent and sets accessory policy before entering the event loop",()=>{
 const plist=readFileSync("src-tauri/Info.plist","utf8")
 expect(plist).toMatch(/<key>LSUIElement<\/key>\s*<true\s*\/>/)
 const source=readFileSync("src-tauri/src/lib.rs","utf8")
 const policy=source.indexOf("app.set_activation_policy(tauri::ActivationPolicy::Accessory)")
 expect(source.indexOf(".build({")).toBeGreaterThan(0)
 expect(policy).toBeGreaterThan(source.indexOf(".build({"))
 expect(source.indexOf("app.run(")).toBeGreaterThan(policy)
})
