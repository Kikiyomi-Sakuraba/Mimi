const { app } = require('electron')
const assert = require('node:assert/strict')
app.setPath('userData', require('fs').mkdtempSync('/tmp/mimi-first-'))
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (s) => wc.executeJavaScript(s, true),
      wait = () => new Promise((r) => setTimeout(r, 450))
    try {
      await wait()
      await js('document.querySelector("#settings").click()')
      assert(await js('document.querySelector("#webWindow").checked'))
      assert.equal(
        await js('document.querySelector("[data-theme=system]").getAttribute("aria-pressed")'),
        'true',
      )
      assert.deepEqual(
        await js('["opacity","glass","blur"].map(id=>document.getElementById(id).value)'),
        ['50', '50', '4'],
      )
      await js('document.querySelector("dialog").close()')
      for (const n of [1, 2, 3]) {
        await js(
          'document.querySelectorAll("nav button")[' +
            (n - 1) +
            '].click();document.querySelector("#mini").click()',
        )
        await wait()
        const [h, bottom, count] = await js(
          '[innerHeight,[...document.querySelectorAll(".mini")].at(-1).getBoundingClientRect().bottom,document.querySelectorAll(".mini").length]',
        )
        console.log(h, bottom, count)
        assert.equal(count, n)
        assert.ok(Math.abs(bottom-h) <= 0.5)
        await js('document.querySelector(".expand").click()')
        await wait()
      }
      console.log('PASS defaults & mini heights')
      app.exit(0)
    } catch (e) {
      console.log(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
