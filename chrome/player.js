(function(){const browser={i18n:chrome.i18n,windows:chrome.windows,storage:chrome.storage,tabs:chrome.tabs,runtime:{getURL:path=>chrome.runtime.getURL(path),sendMessage:m=>chrome.runtime.sendMessage(m),onMessage:{addListener:fn=>chrome.runtime.onMessage.addListener((m,s,reply)=>{Promise.resolve(fn(m,s)).then(reply,()=>reply(null));return true})}}};
(() => {
  var __create = Object.create;
  var __defProp = Object.defineProperty;
  var __getOwnPropDesc = Object.getOwnPropertyDescriptor;
  var __getOwnPropNames = Object.getOwnPropertyNames;
  var __getProtoOf = Object.getPrototypeOf;
  var __hasOwnProp = Object.prototype.hasOwnProperty;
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

  // desktop/site.cjs
  var require_site = __commonJS({
    "desktop/site.cjs"(exports, module) {
      function biliPage(url) {
        const id = url.pathname.match(
          /^\/(?:[a-z]{2,3}(?:-[a-zA-Z]{2,4})?\/)?video\/(BV[a-zA-Z0-9]{10})\/?$/
        )?.[1];
        const part = url.searchParams.get("p") ?? "1";
        if (!id || !/^[1-9]\d{0,4}$/.test(part) || url.searchParams.getAll("p").length > 1) return;
        return { id, part };
      }
      function same2(url, web) {
        if (!url || !web) return false;
        try {
          const u = new URL(url), w = new URL(web);
          if (u.origin !== w.origin || u.username || u.password) return false;
          if (w.hostname === "www.bilibili.com") {
            const a = biliPage(u), b = biliPage(w);
            return !!a && !!b && a.id === b.id && a.part === b.part;
          }
          return u.pathname.replace(/\/$/, "") === w.pathname.replace(/\/$/, "") && u.searchParams.get("v") === w.searchParams.get("v");
        } catch {
          return false;
        }
      }
      module.exports = { biliPage, same: same2 };
    }
  });

  // src/posters.js
  function candidates(video, doc = document) {
    const urls = /* @__PURE__ */ new Set();
    function add(raw) {
      if (!raw || raw.length > 2048 || urls.size >= 6) return;
      try {
        const url = new URL(raw, doc.baseURI);
        url.hash = "";
        if (url.href.length <= 2048) urls.add(url.href);
      } catch {
      }
    }
    for (const selector of [
      'meta[property="og:image"]',
      'meta[property="og:image:secure_url"]',
      'meta[name="twitter:image"],meta[property="twitter:image"],meta[name="twitter:image:src"]',
      'meta[itemprop="thumbnailUrl"],link[itemprop="thumbnailUrl"],link[rel="image_src"]'
    ]) {
      const el = doc.querySelector(selector);
      add(el?.content || el?.href);
    }
    add(video.poster);
    if (doc.location.hostname === "www.nicovideo.jp") {
      const id = doc.location.pathname.split("/")[2];
      if (/^(?:sm|so|nm)?\d+$/.test(id)) {
        const img = doc.querySelector(
          'a[href="/watch/' + id + '"] img, a[href="https://www.nicovideo.jp/watch/' + id + '"] img, img[itemprop="thumbnailUrl"]'
        );
        if (img?.complete && img.naturalWidth && img.clientWidth) add(img.currentSrc || img.src);
        for (const el of Array.from(doc.querySelectorAll('script[type="application/ld+json"]')).slice(
          0,
          4
        )) {
          try {
            const text = el.textContent;
            if (text.length > 262144) continue;
            const data = JSON.parse(text);
            const obj = Array.isArray(data) ? data[0] : data;
            if (obj?.["@type"] === "VideoObject") {
              const value = obj.thumbnailUrl;
              add(Array.isArray(value) ? value[0] : value);
            }
          } catch {
          }
        }
      }
    }
    return [...urls];
  }

  // src/firefox.js
  var import_site = __toESM(require_site(), 1);

  // src/fade.js
  function envelope(clip, duration) {
    const { start = 0, end = 0, tail = 0, fadeIn = 0, fadeOut = 0 } = clip || {};
    const stop = end ? Math.min(end, duration) : duration - tail;
    const scale = Math.min(1, Math.max(0, stop - start) / (fadeIn + fadeOut || 1));
    return { start, stop, rise: fadeIn * scale, fall: fadeOut * scale };
  }
  function fadeAt(env, t) {
    const { start, stop, rise, fall } = env;
    return Math.max(0, Math.min(1, rise ? (t - start) / rise : 1, fall ? (stop - t) / fall : 1));
  }
  function schedule(ctx, gain, a, clip) {
    const now = ctx.currentTime;
    gain.cancelScheduledValues(now);
    if (!Number.isFinite(a.duration) || !(clip?.fadeIn || clip?.fadeOut)) {
      gain.setValueAtTime(1, now);
      return;
    }
    const env = envelope(clip, a.duration), t = a.currentTime;
    gain.setValueAtTime(fadeAt(env, t), now);
    if (a.paused || a.seeking || a.readyState < 3 || a.playbackRate <= 0) return;
    const { start, rise, stop, fall } = env;
    const at = (x) => now + (x - t) / a.playbackRate;
    if (rise && t < start + rise) gain.linearRampToValueAtTime(1, at(start + rise));
    if (fall && t < stop) {
      if (t < stop - fall) gain.setValueAtTime(1, at(stop - fall));
      gain.linearRampToValueAtTime(0, at(stop));
    }
  }

  // src/firefox.js
  function clock(text) {
    const s = text?.trim();
    return /^\d+(?::\d{1,2}){1,2}$/.test(s) ? s.split(":").reduce((a, n) => a * 60 + Number(n), 0) : 0;
  }
  function youtube() {
    const root = document.querySelector("#movie_player");
    if (!root) return {};
    const video = root.querySelector("video.html5-main-video");
    if (root.matches(".ad-showing,.ad-interrupting")) return { video, ad: true };
    const length = clock(root.querySelector(".ytp-time-duration")?.textContent);
    const id = new URL(location.href).searchParams.get("v");
    return {
      video,
      verified: !!length && document.querySelector("ytd-watch-flexy[video-id]")?.getAttribute("video-id") === id && Math.abs(video?.duration - length) < 1.1
    };
  }
  function nico() {
    const visible = Array.from(document.querySelectorAll("video")).filter(
      (v) => v.clientWidth > 0 && v.clientHeight > 0
    );
    if (visible.length !== 1) return {};
    const video = visible[0];
    const meta = document.querySelector(
      'meta[property="video:duration"],meta[property="og:video:duration"],meta[itemprop="duration"]'
    )?.content;
    const iso = /^PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?$/i.exec(meta);
    const duration = iso ? 3600 * (+iso[1] || 0) + 60 * (+iso[2] || 0) + (+iso[3] || 0) : Number(meta);
    const matches = (n) => n > 0 && Math.abs(video.duration - n) < 1.1;
    const seek = document.querySelector('[role="slider"][aria-valuemax][aria-valuetext*=":"]');
    const label = seek?.getAttribute("aria-valuetext") || "";
    const text = label.includes("/") ? label.split("/").at(-1) : "";
    return { video, verified: matches(duration) || matches(clock(text)) };
  }
  function bilibili() {
    const root = document.querySelector("#bilibili-player, .bpx-player-container");
    const video = root?.querySelector(".bpx-player-video-wrap video, video");
    if (!video) return {};
    const ad = !!root.querySelector(".bpx-player-ad-wrap video,.bpx-player-ad-video");
    const d = clock(root.querySelector(".bpx-player-ctrl-time-duration")?.textContent);
    return { video, ad, verified: !ad && !!d && Math.abs(d - video.duration) < 1.1 };
  }
  function canProcess(v) {
    if (v.mediaKeys || v.srcObject || !v.currentSrc) return false;
    try {
      return new URL(v.currentSrc).origin === location.origin || !!v.crossOrigin;
    } catch {
      return false;
    }
  }
  function audioGraph(v, ctx) {
    const stereo = ctx.createGain(), split = ctx.createChannelSplitter(2), join = ctx.createChannelMerger(2);
    stereo.channelCount = 2;
    stereo.channelCountMode = "explicit";
    stereo.connect(split);
    const paths = [0, 1, 2, 3].map((i) => {
      const gain = ctx.createGain();
      gain.gain.value = i % 3 === 0 ? 1 : 0;
      split.connect(gain, i >> 1);
      gain.connect(join, 0, i % 2);
      return gain;
    });
    const pan = ctx.createStereoPanner(), fade = ctx.createGain();
    join.connect(pan).connect(fade).connect(ctx.destination);
    ctx.createMediaElementSource(v).connect(stereo);
    let key;
    return {
      apply(config) {
        const { mono, flip, pan: balance } = config;
        const next = [mono, flip, balance].join("/");
        if (key === next) return;
        key = next;
        const levels = mono ? [0.5, 0.5, 0.5, 0.5] : flip ? [0, 1, 1, 0] : [1, 0, 0, 1];
        paths.forEach((p, i) => p.gain.setTargetAtTime(levels[i], ctx.currentTime, 0.01));
        pan.pan.setTargetAtTime(balance || 0, ctx.currentTime, 0.01);
      },
      fade: (clip) => schedule(ctx, fade.gain, v, clip)
    };
  }
  function connect() {
    const graphs = /* @__PURE__ */ new WeakMap(), failures = /* @__PURE__ */ new WeakSet();
    let ctx, current, action, volume, blocked = false, seen, web, clip, previous = "", timer, finish = false, applied = false, at = Date.now();
    const identify = location.hostname === "www.youtube.com" ? youtube : location.hostname === "www.bilibili.com" ? bilibili : nico;
    let manual, token, awaitingAudio = false;
    function inspect() {
      const info = identify();
      const v = info.video;
      if (!v || info.ad || v !== current || manual && (manual.src !== v.currentSrc || Math.abs(manual.duration - v.duration) > 0.25))
        manual = null;
      if (manual && manual.video === v) info.verified = true;
      return info;
    }
    function matches() {
      return (0, import_site.same)(location.href, web);
    }
    function updateAudio(v, config, range) {
      const needed = config.mono || config.flip || config.pan || range?.fadeIn || range?.fadeOut;
      let graph = graphs.get(v);
      if (!graph && needed) {
        if (!canProcess(v)) return "\u3053\u306E\u52D5\u753B\u306E\u97F3\u58F0\u52A0\u5DE5\u306F\u5229\u7528\u3067\u304D\u307E\u305B\u3093";
        if (!failures.has(v)) {
          try {
            ctx ??= new AudioContext();
            if (ctx.state !== "running") {
              if (!awaitingAudio) {
                awaitingAudio = true;
                ctx.resume().catch(() => {
                }).finally(() => {
                  awaitingAudio = false;
                });
              }
              return "\u97F3\u58F0\u52A0\u5DE5\u3092\u4F7F\u3046\u306B\u306F\u30D6\u30E9\u30A6\u30B6\u30FC\u3067\u52D5\u753B\u3092\u30AF\u30EA\u30C3\u30AF\u3057\u3066\u304F\u3060\u3055\u3044";
            }
            graph = audioGraph(v, ctx);
            graphs.set(v, graph);
          } catch {
            failures.add(v);
          }
        }
        if (!graph) return "\u97F3\u58F0\u52A0\u5DE5\u306B\u63A5\u7D9A\u3067\u304D\u307E\u305B\u3093\u3002SoundFixer\u306A\u3069\u3068\u306E\u4F75\u7528\u3092\u3054\u78BA\u8A8D\u304F\u3060\u3055\u3044";
      }
      if (graph) {
        graph.apply(config);
        graph.fade(range);
      }
      return "";
    }
    function guard() {
      clearTimeout(timer);
      const v = current;
      if (!v || !clip || !applied || finish || !matches()) return;
      const { verified, video, ad } = inspect();
      if (!verified || ad || video !== v) return;
      graphs.get(v)?.fade(clip);
      if (v.seeking || v.paused || v.ended) return;
      const { stop } = envelope(clip, v.duration);
      if (stop >= v.duration) return;
      const remaining = stop - v.currentTime;
      if (remaining <= 0) {
        finish = true;
        v.pause();
        return;
      }
      if (remaining < 2 && v.playbackRate > 0)
        timer = setTimeout(guard, Math.max(15, remaining * 1e3 / v.playbackRate));
    }
    const events = ["timeupdate", "playing", "seeked", "ratechange", "pause", "waiting"];
    function detach() {
      clearTimeout(timer);
      if (current) {
        for (const type of events) current.removeEventListener(type, guard);
        const g = graphs.get(current);
        if (g) {
          g.apply({});
          g.fade(null);
        }
      }
      current = null;
      manual = null;
      token = null;
      seen = null;
      applied = false;
      finish = false;
    }
    browser.runtime.onMessage.addListener(async (m) => {
      web = m.web;
      if (!matches()) {
        detach();
        return { state: "lost" };
      }
      if (m.action) action = m.action;
      if (Number.isFinite(m.volume)) volume = m.volume;
      const config = m.config || {};
      clip = config.clip;
      let { video: v, verified, ad } = inspect();
      if (!v) {
        detach();
        return { state: Date.now() - at > 15e3 ? "wait" : "loading" };
      }
      if (current !== v) {
        detach();
        current = v;
        for (const type of events) v.addEventListener(type, guard);
      }
      const key = JSON.stringify(clip);
      if (key !== previous) {
        previous = key;
        applied = false;
        finish = false;
      }
      if (v.error) return { state: "error" };
      if (volume !== void 0) {
        v.volume = Math.min(1, Math.max(0, volume));
        volume = void 0;
      }
      if (action === "pause") {
        v.pause();
        action = null;
        blocked = false;
      }
      const known = Number.isFinite(v.duration) && v.duration > 0;
      if (!verified && !ad && known && clip && identify !== youtube) {
        if (!token || token.video !== v || token.src !== v.currentSrc || token.duration !== v.duration)
          token = { id: crypto.randomUUID(), video: v, src: v.currentSrc, duration: v.duration };
        if (m.confirm === token.id) {
          manual = token;
          verified = true;
        }
      } else token = null;
      if (!verified || ad) {
        seen = null;
        graphs.get(v)?.fade(null);
      }
      if (ad) {
        applied = false;
        finish = false;
      }
      const { start, stop } = envelope(clip, v.duration);
      if (verified && known && !ad && clip) {
        if (stop <= start) {
          v.pause();
          return { state: "invalid", duration: v.duration, current: v.currentTime };
        }
        if (!applied && v.seekable.length) {
          if (v.currentTime < start || v.currentTime >= stop || !seen && start > 0 && Math.abs(v.currentTime - start) > 1)
            v.currentTime = start;
          applied = true;
        }
      }
      let notice = "";
      if (!ad && known) notice = updateAudio(v, config, verified ? clip : null);
      if (action === "play" && (v.readyState >= 1 || v.currentSrc) && !v.ended && !finish) {
        action = null;
        blocked = false;
        if (v.paused)
          v.play().catch((e) => {
            if (v === current && e.name === "NotAllowedError") blocked = true;
          });
      }
      if (!v.paused) blocked = false;
      if (ad) return { state: blocked ? "blocked" : v.paused ? "wait" : "playing" };
      if (known && Number.isFinite(m.time) && v.seekable.length)
        v.currentTime = Math.max(0, Math.min(m.time, v.duration));
      if (verified && !v.paused && !v.ended && v.currentTime > 0) seen = { v, d: v.duration };
      const confirmed = verified && seen?.v === v && Math.abs(seen.d - v.duration) < 0.25;
      if (!known) notice = "";
      if (clip && known && !verified) notice = "\u672C\u7DE8\u3092\u7167\u5408\u3067\u304D\u306A\u3044\u305F\u3081\u3001\u7BC4\u56F2\u6307\u5B9A\u3068\u30D5\u30A7\u30FC\u30C9\u3092\u4FDD\u7559\u4E2D";
      if (!blocked && verified && clip) guard();
      const state = finish && verified ? "ended" : v.ended ? confirmed ? "ended" : "wait" : !v.paused ? v.readyState < 3 ? "buffer" : "playing" : blocked ? "blocked" : action ? "loading" : "paused";
      return {
        state,
        confirm: !blocked && !verified && token ? token.id : "",
        notice: blocked ? "" : notice,
        current: known ? v.currentTime : 0,
        duration: known ? v.duration : 0,
        poster: config.thumbnail && m.poster ? candidates(v) : void 0,
        title: document.title.slice(0, 190)
      };
    });
    window.addEventListener("pagehide", detach);
  }
  if (!globalThis.mimiController) {
    globalThis.mimiController = true;
    connect();
  }
})();

})();
