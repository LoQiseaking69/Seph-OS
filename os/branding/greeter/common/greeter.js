// SephOS web-greeter logic (nody-greeter / web-greeter 3.x `lightdm` API).
// No credentials are stored; the password lives only in the input until it is sent to PAM.
(function () {
  "use strict";
  const $ = (id) => document.getElementById(id);
  let user = "", pass = "", busy = false;

  function say(text, kind, ms) {
    const m = $("msg");
    m.textContent = text; m.className = "show " + (kind || "info");
    clearTimeout(say.t);
    if (ms) say.t = setTimeout(() => m.classList.remove("show"), ms);
  }

  function fail(text) {
    busy = false; $("go").disabled = false;
    $("pass").value = ""; $("pass").focus();
    const f = $("login-fields");
    f.classList.remove("shake"); void f.offsetWidth; f.classList.add("shake");
    say(text || "ACCESS DENIED", "err", 3500);
  }

  function sessionKey() {
    const s = $("sessions");
    return (s && s.value) || window.lightdm.default_session;
  }

  function submit(ev) {
    if (ev) ev.preventDefault();
    if (busy) return;
    user = $("user").value.trim(); pass = $("pass").value;
    if (!user) { $("user").focus(); return fail("ENTER USERNAME"); }
    busy = true; $("go").disabled = true;
    say("AUTHENTICATING…", "ok");
    const ld = window.lightdm;
    if (ld.in_authentication) ld.cancel_authentication();
    ld.authenticate(user);
  }

  function wire() {
    const ld = window.lightdm;
    ld.show_prompt.connect((_text, type) => {
      if (!busy) return;
      if (type === 0) ld.respond(user);          // username prompt
      else ld.respond(pass);                     // password / secret prompt
    });
    ld.show_message.connect((text, type) => { if (type === 1) say(String(text).toUpperCase(), "err", 4000); });
    ld.authentication_complete.connect(() => {
      if (ld.is_authenticated) {
        say("ACCESS GRANTED", "ok");
        document.body.classList.add("leaving");
        setTimeout(() => ld.start_session(sessionKey()), 900);
      } else {
        ld.cancel_authentication();
        fail("ACCESS DENIED");
      }
    });

    $("login").addEventListener("submit", submit);
    $("pass").addEventListener("keydown", (e) => { if (e.key === "Enter") submit(e); });
    $("user").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); $("pass").focus(); } });
    $("forgot").onclick = () => say("Ask an administrator to reset it:  sudo passwd <user>", "info", 6000);
    $("shutdown").onclick = () => { if (ld.can_shutdown) { say("POWERING DOWN", "ok"); ld.shutdown(); } else say("SHUTDOWN NOT PERMITTED", "err", 3000); };
    $("restart").onclick = () => { if (ld.can_restart) { say("RESTARTING", "ok"); ld.restart(); } else say("RESTART NOT PERMITTED", "err", 3000); };

    // sessions
    const sel = $("sessions");
    if (sel && ld.sessions) {
      ld.sessions.forEach((s) => { const o = document.createElement("option"); o.value = s.key; o.textContent = s.name.toUpperCase(); sel.appendChild(o); });
      sel.value = ld.default_session || (ld.sessions[0] && ld.sessions[0].key) || "";
      if (ld.sessions.length < 2) $("session").style.display = "none";
    }
    // prefill the last / only user
    const users = ld.users || [];
    const cfg = window.SEPHOS_GREETER || {};
    const last = ld.select_user_hint || cfg.defaultUser || (users.length === 1 ? users[0].username : "");
    if (last) { $("user").value = last; $("pass").focus(); } else $("user").focus();
    tick(); setInterval(tick, 1000);
  }

  function tick() {
    const d = new Date(), p = (n) => String(n).padStart(2, "0");
    $("clock").textContent = `${d.getFullYear()}.${p(d.getMonth() + 1)}.${p(d.getDate())}  ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
  }

  let started = false;
  function start() { if (started || !window.lightdm) return; started = true; wire(); }
  window.addEventListener("GreeterReady", start);
  // older builds expose lightdm immediately without the event
  window.addEventListener("load", () => setTimeout(start, 300));
})();
