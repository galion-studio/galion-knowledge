"use strict";

// Eleventy dev-server hook. Does not listen by itself.
// Dev server 2.1.2 listens with { port } only, which is every interface.
// bindLoopback() makes that listen call use 127.0.0.1. Nothing calls it
// until eleventy.config.js loads this file for a review serve.
// Live card JSON and decisions are answered only for a loopback client.

const HOST = "127.0.0.1";

function bindLoopback() {
  const DevServer = require("@11ty/eleventy-dev-server");
  if (!DevServer || typeof DevServer.prototype._serverListen !== "function") {
    throw new Error("Eleventy dev server cannot be bound to 127.0.0.1");
  }
  DevServer.prototype._serverListen = function (port) {
    this.server.listen({ port, host: HOST });
  };
}

const { loadPublic, appendDecision } = require("./io");

const MAX_BODY = 4096;

function loopback(req) {
  const addr = req.socket && req.socket.remoteAddress;
  return addr === "127.0.0.1" || addr === "::1" || addr === "::ffff:127.0.0.1";
}

function localHost(req) {
  const host = String(req.headers.host || "").toLowerCase();
  return (
    host === "127.0.0.1" ||
    host.startsWith("127.0.0.1:") ||
    host === "localhost" ||
    host.startsWith("localhost:") ||
    host.startsWith("[::1]")
  );
}

function pathname(req) {
  const raw = req.url || "/";
  const cut = raw.indexOf("?");
  return cut === -1 ? raw : raw.slice(0, cut);
}

function send(res, status, obj) {
  const body = JSON.stringify(obj);
  res.statusCode = status;
  res.setHeader("Content-Type", "application/json; charset=utf-8");
  res.setHeader("Cache-Control", "no-store");
  res.setHeader("X-Content-Type-Options", "nosniff");
  res.end(body);
}

function readBody(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let size = 0;
    let failed = false;
    req.on("data", (chunk) => {
      if (failed) return;
      size += chunk.length;
      if (size > MAX_BODY) {
        failed = true;
        const err = new Error("Body is too large.");
        err.status = 413;
        reject(err);
        req.destroy();
        return;
      }
      chunks.push(chunk);
    });
    req.on("end", () => {
      if (!failed) resolve(Buffer.concat(chunks).toString("utf8"));
    });
    req.on("error", () => {
      if (failed) return;
      failed = true;
      const err = new Error("Could not read the request.");
      err.status = 400;
      reject(err);
    });
  });
}

function middleware(req, res, next) {
  const path = pathname(req);
  const live = req.method === "GET" && path === "/review/data.json";
  const post = req.method === "POST" && path === "/review/decision";
  if (!live && !post) return next();
  if (!loopback(req) || !localHost(req)) {
    return send(res, 403, { ok: false, error: "Local only." });
  }
  const dir = (process.env.GALION_CARDGEN_DIR || "").trim();
  if (!dir) return send(res, 404, { ok: false, error: "GALION_CARDGEN_DIR is unset." });
  if (live) {
    try {
      return send(res, 200, loadPublic(dir));
    } catch {
      return send(res, 500, { ok: false, error: "The card folder could not be read." });
    }
  }
  const type = String(req.headers["content-type"] || "").split(";")[0].trim().toLowerCase();
  if (type !== "application/json") {
    return send(res, 415, { ok: false, error: "Send JSON." });
  }
  readBody(req)
    .then((raw) => {
      let input;
      try {
        input = JSON.parse(raw || "{}");
      } catch {
        return send(res, 400, { ok: false, error: "Not JSON." });
      }
      if (!input || typeof input !== "object" || Array.isArray(input)) {
        return send(res, 400, { ok: false, error: "Not JSON." });
      }
      let result;
      try {
        result = appendDecision(dir, input);
      } catch {
        return send(res, 500, { ok: false, error: "The decision was not written." });
      }
      const status = result.status;
      delete result.status;
      send(res, status, result);
    })
    .catch((err) => {
      send(res, err.status || 400, { ok: false, error: err.message || "Bad request." });
    });
}

module.exports = { middleware, bindLoopback, HOST };
