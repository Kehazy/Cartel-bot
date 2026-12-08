// Lanceur pour les hébergeurs « Node.js » (Pterodactyl / Bot-Hosting) : Le Cartel est écrit en Rust,
// ce fichier ne fait que démarrer le binaire Linux `nexus` placé à côté de lui.
'use strict';
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const dir = __dirname;
const bin = path.join(dir, 'nexus');

if (!fs.existsSync(bin)) {
  console.error('[Le Cartel] Fichier « nexus » introuvable : envoyez le binaire Linux à côté de index.js.');
  process.exit(1);
}
if (!fs.existsSync(path.join(dir, '.env'))) {
  console.error('[Le Cartel] Fichier .env introuvable : créez-le à partir de .env.example.');
  process.exit(1);
}
fs.chmodSync(bin, 0o755);

const env = { ...process.env };
// Pterodactyl fournit le port attribué au serveur : le dashboard doit écouter dessus, sur toutes les interfaces.
if (env.SERVER_PORT) env.BIND_ADDR = `0.0.0.0:${env.SERVER_PORT}`;

const child = spawn(bin, [], { cwd: dir, env, stdio: 'inherit' });
for (const sig of ['SIGINT', 'SIGTERM']) process.on(sig, () => child.kill(sig));
child.on('exit', (code, signal) => process.exit(code ?? (signal ? 1 : 0)));
