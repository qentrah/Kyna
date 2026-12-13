const path = require('node:path');

const roles = {
  types: ['Types', 'Shared interfaces and type aliases', 'T', 'purple', 'kyna.type'],
  routes: ['Routes', 'URL registrations and route handlers', 'R', 'rose', 'kyna.route'],
  models: ['Models', 'Domain data and model operations', 'M', 'rose', 'kyna.route'],
  middleware: ['Middleware', 'Request processing shared across routes', 'W', 'blue', 'kyna.middleware'],
  controllers: ['Controllers', 'Actions called by route handlers', 'C', 'blue', 'kyna.middleware']
};

function projectRole(file) {
  const name = path.basename(file).toLowerCase();
  if (/\.(?:t\.kyna|t\.ky|kyna\.d|ky\.d|d\.ky)$/.test(name)) return 'types';
  if (Object.hasOwn(roles, name)) return name;
  if (name === 'router' || name === 'routers') return 'routes';
  if (!/\.(?:kyna|ky)$/.test(name)) return;
  const suffix = name.split('.').at(-2);
  const aliases = {model:'models', controller:'controllers', route:'routes', router:'routes', middleware:'middleware'};
  if (Object.hasOwn(aliases, suffix)) return aliases[suffix];
  const parts = path.dirname(file).split(path.sep);
  const source = parts.lastIndexOf('src');
  if (source >= 0) return parts.slice(source + 1).reverse().map(part =>
    part === 'router' || part === 'routers' ? 'routes' : part).find(part => Object.hasOwn(roles, part));
}

module.exports = { projectRole, roles };
