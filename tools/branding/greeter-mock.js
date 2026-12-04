// Browser-preview stand-in for the lightdm object (never shipped in the image).
(function () {
  const sig = () => { const cbs = []; return { connect: (f) => cbs.push(f), emit: (...a) => cbs.forEach((f) => f(...a)) }; };
  const ld = { show_prompt: sig(), show_message: sig(), authentication_complete: sig(),
    in_authentication: false, is_authenticated: false, can_shutdown: true, can_restart: true,
    default_session: "xfce", sessions: [{ key: "xfce", name: "Xfce Session" }],
    users: [{ username: "admin" }], select_user_hint: "admin", _user: "",
    authenticate(u) { this.in_authentication = true; this._user = u; setTimeout(() => this.show_prompt.emit("Password: ", 1), 50); },
    respond(p) { setTimeout(() => { this.is_authenticated = p === "hermitech"; this.in_authentication = false; this.authentication_complete.emit(); }, 400); },
    cancel_authentication() { this.in_authentication = false; },
    start_session(k) { console.log("start_session", k); }, shutdown() {}, restart() {} };
  window.lightdm = ld;
  window.addEventListener("load", () => window.dispatchEvent(new Event("GreeterReady")));
})();
