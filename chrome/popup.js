(function(){const browser={i18n:chrome.i18n,windows:chrome.windows,storage:chrome.storage,tabs:chrome.tabs,runtime:{getURL:path=>chrome.runtime.getURL(path),sendMessage:m=>chrome.runtime.sendMessage(m),onMessage:{addListener:fn=>chrome.runtime.onMessage.addListener((m,s,reply)=>{Promise.resolve(fn(m,s)).then(reply,()=>reply(null));return true})}}};
(() => {
  var __create = Object.create;
  var __defProp = Object.defineProperty;
  var __getOwnPropDesc = Object.getOwnPropertyDescriptor;
  var __getOwnPropNames = Object.getOwnPropertyNames;
  var __getProtoOf = Object.getPrototypeOf;
  var __hasOwnProp = Object.prototype.hasOwnProperty;
  var __esm = (fn, res, err) => function __init() {
    if (err) throw err[0];
    try {
      return fn && (res = (0, fn[__getOwnPropNames(fn)[0]])(fn = 0)), res;
    } catch (e) {
      throw err = [e], e;
    }
  };
  var __commonJS = (cb, mod) => function __require() {
    try {
      return mod || (0, cb[__getOwnPropNames(cb)[0]])((mod = { exports: {} }).exports, mod), mod.exports;
    } catch (e) {
      throw mod = 0, e;
    }
  };
  var __copyProps = (to, from, except, desc) => {
    if (from && typeof from === "object" || typeof from === "function") {
      for (let key of __getOwnPropNames(from))
        if (!__hasOwnProp.call(to, key) && key !== except)
          __defProp(to, key, { get: () => from[key], enumerable: !(desc = __getOwnPropDesc(from, key)) || desc.enumerable });
    }
    return to;
  };
  var __toESM = (mod, isNodeMode, target) => (target = mod != null ? __create(__getProtoOf(mod)) : {}, __copyProps(
    // If the importer is in node compatibility mode or this is not an ESM
    // file that has been converted to a CommonJS file using a Babel-
    // compatible transform (i.e. "__esModule" has not been set), then set
    // "default" to the CommonJS "module.exports" for node compatibility.
    isNodeMode || !mod || !mod.__esModule ? __defProp(target, "default", { value: mod, enumerable: true }) : target,
    mod
  ));

  // <define:POPUP_MESSAGES>
  var define_POPUP_MESSAGES_default;
  var init_define_POPUP_MESSAGES = __esm({
    "<define:POPUP_MESSAGES>"() {
      define_POPUP_MESSAGES_default = { \u30DA\u30A4\u30F3: ["Pane", "\u9762\u677F", "\u9762\u677F", "\uD328\uB110"], \u518D\u751F: ["Play", "\u64AD\u653E", "\u64AD\u653E", "\uC7AC\uC0DD"], \u7D42\u4E86: ["End", "\u7ED3\u675F", "\u7D50\u675F", "\uC885\uB8CC"], \u30AA\u30D5: ["Off", "\u5DF2\u5173\u95ED", "\u5DF2\u95DC\u9589", "\uAEBC\uC9D0"], \u89E3\u9664: ["Remove", "\u79FB\u9664", "\u79FB\u9664", "\uC81C\uAC70"], \u518D\u751F\u3068\u51FA\u529B: ["Playback & output", "\u64AD\u653E\u4E0E\u8F93\u51FA", "\u64AD\u653E\u8207\u8F38\u51FA", "\uC7AC\uC0DD \uBC0F \uCD9C\uB825"], \u8A2D\u5B9A: ["Settings", "\u8BBE\u7F6E", "\u8A2D\u5B9A", "\uC124\uC815"], \u51FA\u529B: ["Output", "\u8F93\u51FA", "\u8F38\u51FA", "\uCD9C\uB825"], \u672A\u63A5\u7D9A: ["Disconnected", "\u672A\u8FDE\u63A5", "\u672A\u9023\u7DDA", "\uC5F0\uACB0 \uC548 \uB428"], \u63A5\u7D9A\u5F85\u3061: ["Waiting for connection", "\u7B49\u5F85\u8FDE\u63A5", "\u7B49\u5F85\u9023\u7DDA", "\uC5F0\uACB0 \uB300\uAE30 \uC911"], \u63A5\u7D9A\u6E08\u307F: ["Connected", "\u5DF2\u8FDE\u63A5", "\u5DF2\u9023\u7DDA", "\uC5F0\uACB0\uB428"], \u30DA\u30A2\u30EA\u30F3\u30B0\u89E3\u9664: ["Unpair", "\u89E3\u9664\u914D\u5BF9", "\u89E3\u9664\u914D\u5C0D", "\uC5F0\uACB0 \uD574\uC81C"], \u63A5\u7D9A\u30B3\u30FC\u30C9: ["Pairing code", "\u8FDE\u63A5\u7801", "\u9023\u7DDA\u78BC", "\uC5F0\uACB0 \uCF54\uB4DC"], \u753B\u50CF: ["Images", "\u56FE\u7247", "\u5716\u7247", "\uC774\uBBF8\uC9C0"], \u5C02\u7528\u30A6\u30A3\u30F3\u30C9\u30A6\u3092\u958B\u3051\u306A\u304B\u3063\u305F\u305F\u3081\u901A\u5E38\u30BF\u30D6\u3067\u518D\u751F\u3057\u3066\u3044\u307E\u3059: ["Could not open a dedicated window. Playing in a regular tab.", "\u65E0\u6CD5\u6253\u5F00\u4E13\u7528\u7A97\u53E3\uFF0C\u5DF2\u6539\u7528\u666E\u901A\u6807\u7B7E\u9875\u64AD\u653E\u3002", "\u7121\u6CD5\u958B\u555F\u5C08\u7528\u8996\u7A97\uFF0C\u5DF2\u6539\u7528\u666E\u901A\u6A19\u7C64\u9801\u64AD\u653E\u3002", "\uC804\uC6A9 \uCC3D\uC744 \uC5F4 \uC218 \uC5C6\uC5B4 \uC77C\uBC18 \uD0ED\uC5D0\uC11C \uC7AC\uC0DD\uD569\uB2C8\uB2E4"], "\u63A5\u7D9A\u3067\u304D\u307E\u305B\u3093\u3002Mimi\u306E\u63A5\u7D9A\u30B3\u30FC\u30C9\u3092\u78BA\u8A8D\u3057\u3066\u304F\u3060\u3055\u3044": ["Cannot connect. Check the pairing code in Mimi.", "\u65E0\u6CD5\u8FDE\u63A5\uFF0C\u8BF7\u68C0\u67E5 Mimi \u8FDE\u63A5\u7801\u3002", "\u7121\u6CD5\u9023\u7DDA\uFF0C\u8ACB\u6AA2\u67E5 Mimi \u9023\u7DDA\u78BC\u3002", "\uC5F0\uACB0\uD560 \uC218 \uC5C6\uC2B5\uB2C8\uB2E4. Mimi \uC5F0\uACB0 \uCF54\uB4DC\uB97C \uD655\uC778\uD558\uC138\uC694"], \u81EA\u52D5\u518D\u63A5\u7D9A\u5F85\u3061: ["Waiting to reconnect", "\u7B49\u5F85\u81EA\u52A8\u91CD\u8FDE", "\u7B49\u5F85\u81EA\u52D5\u91CD\u9023", "\uC790\uB3D9 \uC7AC\uC5F0\uACB0 \uB300\uAE30 \uC911"], \u63A5\u7D9A\u4E2D: ["Connecting", "\u6B63\u5728\u8FDE\u63A5", "\u6B63\u5728\u9023\u7DDA", "\uC5F0\uACB0 \uC911"], \u30B3\u30FC\u30C9\u3092\u78BA\u8A8D\u3057\u3066\u304F\u3060\u3055\u3044: ["Check your code", "\u8BF7\u68C0\u67E5\u8FDE\u63A5\u7801", "\u8ACB\u6AA2\u67E5\u9023\u7DDA\u78BC", "\uCF54\uB4DC\uB97C \uD655\uC778\uD558\uC138\uC694"], \u63A5\u7D9A: ["Connect", "\u8FDE\u63A5", "\u9023\u7DDA", "\uC5F0\uACB0"], \u63A5\u7D9A\u72B6\u6CC1\u3092\u78BA\u8A8D\u4E2D: ["Checking connection", "\u6B63\u5728\u68C0\u67E5\u8FDE\u63A5\u72B6\u6001", "\u6B63\u5728\u6AA2\u67E5\u9023\u7DDA\u72C0\u614B", "\uC5F0\uACB0 \uC0C1\uD0DC \uD655\uC778 \uC911"], \u63A5\u7D9A\u30B3\u30FC\u30C9\u3092\u8CBC\u308A\u4ED8\u3051: ["Paste pairing code", "\u7C98\u8D34\u8FDE\u63A5\u7801", "\u8CBC\u4E0A\u9023\u7DDA\u78BC", "\uC5F0\uACB0 \uCF54\uB4DC \uBD99\uC5EC\uB123\uAE30"], "\u300C\u8A2D\u5B9A\u300D\u2192\u300C\u518D\u751F\u3068\u51FA\u529B\u300D\u3067\u767A\u884C\u3057\u305F\u30B3\u30FC\u30C9\u3092\u4F7F\u3044\u307E\u3059\u3002\u63A5\u7D9A\u5148\u306F\u3053\u306EPC\u5185\u306EMimi\u3067\u3059\u3002": ["Use the code from Settings \u2192 Playback & output to connect to Mimi on this PC.", "\u4F7F\u7528\u8BBE\u7F6E \u2192 \u64AD\u653E\u4E0E\u8F93\u51FA\u4E2D\u751F\u6210\u7684\u4EE3\u7801\u8FDE\u63A5\u6B64\u7535\u8111\u4E0A\u7684 Mimi\u3002", "\u4F7F\u7528\u8A2D\u5B9A \u2192 \u64AD\u653E\u8207\u8F38\u51FA\u4E2D\u751F\u6210\u7684\u7A0B\u5F0F\u78BC\u9023\u7DDA\u6B64\u96FB\u8166\u4E0A\u7684 Mimi\u3002", "\uC124\uC815 \u2192 \uC7AC\uC0DD \uBC0F \uCD9C\uB825\uC5D0\uC11C \uBC1C\uAE09\uD55C \uCF54\uB4DC\uB85C \uC774 PC\uC758 Mimi\uC5D0 \uC5F0\uACB0\uD558\uC138\uC694."], "Mimi\u306E\u7D42\u4E86\u6642\u306B\u5C02\u7528\u30BF\u30D6\u3092\u9589\u3058\u3001\u6B21\u56DE\u8D77\u52D5\u6642\u306B\u81EA\u52D5\u3067\u518D\u63A5\u7D9A\u3057\u307E\u3059\u3002": ["Dedicated tabs close when Mimi quits. The extension reconnects on the next launch.", "\u9000\u51FA Mimi \u65F6\u4F1A\u5173\u95ED\u4E13\u7528\u6807\u7B7E\u9875\uFF0C\u4E0B\u6B21\u542F\u52A8\u65F6\u81EA\u52A8\u91CD\u8FDE\u3002", "\u9000\u51FA Mimi \u6642\u6703\u95DC\u9589\u5C08\u7528\u6A19\u7C64\u9801\uFF0C\u4E0B\u6B21\u555F\u52D5\u6642\u81EA\u52D5\u91CD\u9023\u3002", "Mimi \uC885\uB8CC \uC2DC \uC804\uC6A9 \uD0ED\uC744 \uB2EB\uACE0 \uB2E4\uC74C \uC2E4\uD589 \uC2DC \uC790\uB3D9\uC73C\uB85C \uB2E4\uC2DC \uC5F0\uACB0\uD569\uB2C8\uB2E4."], \u30B5\u30E0\u30CD\u30A4\u30EB\u8A3A\u65AD: ["Thumbnail diagnostics", "\u7F29\u7565\u56FE\u8BCA\u65AD", "\u7E2E\u5716\u8A3A\u65B7", "\uC378\uB124\uC77C \uC9C4\uB2E8"], \u753B\u50CF\u3092\u53D6\u5F97\u3057\u307E\u3057\u305F: ["Image loaded", "\u5DF2\u83B7\u53D6\u56FE\u7247", "\u5DF2\u53D6\u5F97\u5716\u7247", "\uC774\uBBF8\uC9C0 \uB85C\uB4DC\uB428"], \u78BA\u8A8D\u4E2D: ["Checking", "\u68C0\u67E5\u4E2D", "\u6AA2\u67E5\u4E2D", "\uD655\uC778 \uC911"], \u672A\u5BFE\u5FDC\u306E\u753B\u50CF\u914D\u4FE1\u5148: ["Unsupported image host", "\u4E0D\u652F\u6301\u7684\u56FE\u7247\u6765\u6E90", "\u4E0D\u652F\u63F4\u7684\u5716\u7247\u4F86\u6E90", "\uC9C0\uC6D0\uD558\uC9C0 \uC54A\uB294 \uC774\uBBF8\uC9C0 \uD638\uC2A4\uD2B8"], \u753B\u50CF\u30B5\u30A4\u30BA\u8D85\u904E: ["Image too large", "\u56FE\u7247\u8FC7\u5927", "\u5716\u7247\u904E\u5927", "\uC774\uBBF8\uC9C0 \uD06C\uAE30 \uCD08\uACFC"], \u753B\u50CF\u5F62\u5F0F\u30A8\u30E9\u30FC: ["Image format error", "\u56FE\u7247\u683C\u5F0F\u9519\u8BEF", "\u5716\u7247\u683C\u5F0F\u932F\u8AA4", "\uC774\uBBF8\uC9C0 \uD615\uC2DD \uC624\uB958"], \u753B\u50CF\u5019\u88DC\u306A\u3057: ["No image found", "\u672A\u627E\u5230\u56FE\u7247", "\u627E\u4E0D\u5230\u5716\u7247", "\uC774\uBBF8\uC9C0 \uC5C6\uC74C"], \u901A\u4FE1\u307E\u305F\u306F\u8EE2\u9001\u30A8\u30E9\u30FC: ["Network or redirect error", "\u7F51\u7EDC\u6216\u91CD\u5B9A\u5411\u9519\u8BEF", "\u7DB2\u8DEF\u6216\u91CD\u65B0\u5C0E\u5411\u932F\u8AA4", "\uB124\uD2B8\uC6CC\uD06C \uB610\uB294 \uB9AC\uB514\uB809\uC158 \uC624\uB958"], \u9023\u643A\u4E2D\u306E\u52D5\u753B\u306F\u3042\u308A\u307E\u305B\u3093: ["No active videos", "\u6CA1\u6709\u6B63\u5728\u8FDE\u63A5\u7684\u89C6\u9891", "\u6C92\u6709\u9023\u7DDA\u4E2D\u7684\u5F71\u7247", "\uC5F0\uACB0\uB41C \uB3D9\uC601\uC0C1 \uC5C6\uC74C"] };
    }
  });

  // desktop/language.cjs
  var require_language = __commonJS({
    "desktop/language.cjs"(exports, module) {
      init_define_POPUP_MESSAGES();
      var languages = ["ja", "en", "zh-CN", "zh-TW", "ko"];
      function resolveLang2(choice, system = "ja") {
        if (languages.includes(choice)) return choice;
        const tags = String(system).toLowerCase().split(/[-_]/);
        if (tags[0] === "zh") {
          if (tags.includes("hans")) return "zh-CN";
          return tags.some((t) => ["hant", "tw", "hk", "mo"].includes(t)) ? "zh-TW" : "zh-CN";
        }
        return languages.includes(tags[0]) ? tags[0] : "en";
      }
      function translator2(messages, lang2) {
        const index = languages.indexOf(lang2) - 1;
        return (key) => index >= 0 && Object.hasOwn(messages, key) ? messages[key][index] ?? key : key;
      }
      module.exports = { resolveLang: resolveLang2, translator: translator2 };
    }
  });

  // src/popup.js
  init_define_POPUP_MESSAGES();
  var import_language = __toESM(require_language(), 1);
  var lang = (0, import_language.resolveLang)("system", browser.i18n?.getUILanguage() || navigator.language);
  var tr = (0, import_language.translator)(define_POPUP_MESSAGES_default, lang);
  document.documentElement.lang = lang;
  for (const el of document.querySelectorAll("p,button,summary")) el.textContent = tr(el.textContent);
  for (const attr of ["placeholder", "aria-label"]) {
    const field = document.querySelector("input");
    field.setAttribute(attr, tr(field.getAttribute(attr)));
  }
  var form = document.querySelector("form");
  var input = document.querySelector("input");
  var button = document.querySelector("button");
  var connected = false;
  var lastAction = 0;
  async function update(request) {
    if (request.code || request.disconnect) lastAction = Date.now();
    button.disabled = true;
    const result = await browser.runtime.sendMessage(request);
    button.disabled = false;
    connected = result === "\u63A5\u7D9A\u6E08\u307F";
    input.hidden = input.disabled = connected;
    button.textContent = tr(connected ? "\u30DA\u30A2\u30EA\u30F3\u30B0\u89E3\u9664" : "\u63A5\u7D9A");
    document.querySelector("#forget").hidden = result !== "\u81EA\u52D5\u518D\u63A5\u7D9A\u5F85\u3061";
    document.querySelector("#status").textContent = tr(result);
  }
  form.onsubmit = (e) => {
    e.preventDefault();
    update(connected ? { disconnect: true } : { code: input.value.trim() });
    input.value = "";
  };
  update({});
  document.querySelector("#forget").onclick = () => update({ disconnect: true });
  setInterval(() => {
    if (!button.disabled && !input.value && Date.now() - lastAction > 4e3) update({});
  }, 2e3);
  var labels = {
    off: tr("\u30AA\u30D5"),
    ok: tr("\u753B\u50CF\u3092\u53D6\u5F97\u3057\u307E\u3057\u305F"),
    pending: tr("\u78BA\u8A8D\u4E2D"),
    host: tr("\u672A\u5BFE\u5FDC\u306E\u753B\u50CF\u914D\u4FE1\u5148"),
    size: tr("\u753B\u50CF\u30B5\u30A4\u30BA\u8D85\u904E"),
    format: tr("\u753B\u50CF\u5F62\u5F0F\u30A8\u30E9\u30FC"),
    none: tr("\u753B\u50CF\u5019\u88DC\u306A\u3057"),
    network: tr("\u901A\u4FE1\u307E\u305F\u306F\u8EE2\u9001\u30A8\u30E9\u30FC")
  };
  var details = document.querySelector("details");
  async function diagnose() {
    if (!details.open) return;
    const rows = await browser.runtime.sendMessage({ diagnostics: true });
    document.querySelector("#art").textContent = rows.length ? rows.map(([pane, status]) => tr("\u30DA\u30A4\u30F3") + " " + pane + " \xB7 " + (labels[status] || status)).join("\n") : tr("\u9023\u643A\u4E2D\u306E\u52D5\u753B\u306F\u3042\u308A\u307E\u305B\u3093");
  }
  details.ontoggle = diagnose;
  setInterval(diagnose, 2e3);
})();

})();
