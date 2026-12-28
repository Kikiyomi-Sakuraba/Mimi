"""Exercise the GitHub Pages build from docs/ without external requests."""
from pathlib import Path
from shutil import which
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1] / "docs"
HOME = "https://mimi.test/Mimi/"


def local(route):
    url = route.request.url
    if not url.startswith(HOME):
        route.abort()
        return
    path = ROOT / urlsplit(url).path.removeprefix("/Mimi/")
    route.fulfill(path=path / "index.html" if path.is_dir() else path)


def check(page, locale):
    page.goto(HOME + ("en/" if locale == "en" else ""))
    page.wait_for_selector(".deck")
    assert page.locator("html").get_attribute("lang") == locale
    assert page.locator(".deck").count() == 3
    assert page.locator(".playing").count() == 0
    assert page.evaluate("!window.testAudio")
    assert page.evaluate("""() => Array.from(document.links).every(link =>
        !link.hash || !link.href.startsWith(location.href+'#') ||
        !!document.getElementById(link.hash.slice(1)))""")
    assert page.locator(".download").get_attribute("href").endswith("Windows-x64.zip")
    assert page.evaluate("""() => [...document.querySelectorAll('button,select,input')].every(el =>
        el.textContent.trim() || el.getAttribute('aria-label'))""")
    for width in [320, 390, 591, 800, 801, 1024, 1366, 1920]:
        page.set_viewport_size({"width": width, "height": 800})
        assert page.evaluate("""() => document.documentElement.scrollWidth <= innerWidth &&
            [...document.querySelectorAll('.choose span')].every(el => el.clientWidth >= el.scrollWidth)"""), width

    page.set_viewport_size({"width": 375 if locale == "ja" else 1280, "height": 780})
    page.click('[data-scene="split"]')
    assert page.evaluate("!window.testAudio")
    assert page.eval_on_selector_all(".balance input", "els => els.map(e => +e.value)") == [-100, 0, 100]
    assert page.locator(".volume input").nth(1).input_value() == "0"
    page.click("#all")
    page.wait_for_function("""() => window.testAudio?.state === 'running' &&
        document.querySelectorAll('.playing').length === 3 &&
        [...document.querySelectorAll('.timeline input')].every(e=>+e.value > .1)""")
    a = page.locator(".deck").first
    a.locator(".play").click()
    assert page.locator(".playing").count() == 2
    seek = a.locator(".timeline input")
    seek.press("Home")
    seek.press("Shift+ArrowRight")
    assert seek.input_value() == "5"
    a.locator(".mute").click()
    assert a.locator(".volume input").input_value() == "0"
    a.locator(".mute").click()
    assert a.locator(".volume input").input_value() == "45"
    a.locator(".balance input").press("ArrowRight")
    assert a.locator(".balance input").input_value() == "-80"
    page.click('[data-scene="night"]')
    page.wait_for_selector('.deck:nth-child(3).playing')
    for i in range(8):
        a.locator("select").select_option(str(i))
        page.wait_for_function("""id => {
            const img = document.querySelector('.deck img')
            return img.src.endsWith('/covers/'+id+'.svg') && img.complete && img.naturalWidth > 0
        }""", arg=i)
        assert a.locator(".timeline input").get_attribute("max") == str(36 + 4*i)
    page.evaluate("scrollTo(0,document.body.scrollHeight)")
    page.wait_for_selector(".quick-stop")
    assert page.evaluate("""() => {
        const rect = document.querySelector('.quick-stop').getBoundingClientRect()
        return [...document.querySelectorAll('footer a')].every(a => a.getBoundingClientRect().bottom < rect.top)
    }""")
    page.click(".quick-stop")
    assert page.locator(".playing").count() == 0
    page.click("#reset")
    assert page.eval_on_selector_all("select", "els => els.map(e=>+e.value)") == [0,4,2]
    assert page.eval_on_selector_all(".timeline input", "els => els.every(e=>+e.value===0)")
    assert not page.locator("#notice").text_content()
    page.locator("#faq summary").first.click()
    assert page.locator("#faq details[open]").count() == 1
    print(locale, "site checks passed")


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=which("chromium"),
                                 args=["--autoplay-policy=user-gesture-required"])
    p = browser.new_page()
    p.set_default_timeout(6000)
    errors = []
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.on("requestfailed", lambda r: errors.append(r.url))
    p.route("**/*", local)
    p.add_init_script("""window.AudioContext = class extends AudioContext {
        constructor(){super(); window.testAudio = this}
    }""")
    for lang in ["ja", "en"]:
        check(p, lang)
    browser.close()
    assert not errors, errors
