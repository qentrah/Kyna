const { maskSource } = require('./member-index');

function needsSemicolon(before, after) {
  const code = maskSource(before).trimEnd();
  if (code.length !== before.trimEnd().length || !/[)\]}]$/.test(code)) return false;
  if (/^\s*(?:[.,;:){\]]|=>|&&|\|\||\?\?)/.test(after)) return false;
  const stack = [];
  let opening;
  for (let i = 0; i < code.length; i++) {
    const ch = code[i];
    if ('([{'.includes(ch)) stack.push(i);
    if (')]}'.includes(ch)) {
      opening = stack.pop();
      if (opening === undefined || '([{'.indexOf(code[opening]) !== ')]}'.indexOf(ch)) return false;
    }
  }
  const expressionBrace = i => /(?:[=:,(\[]|\breturn)\s*$/.test(code.slice(0, i));
  const parent = stack.at(-1);
  if (parent !== undefined && (code[parent] !== '{' || expressionBrace(parent))) return false;
  if (code.endsWith('}')) return expressionBrace(opening) || /=>\s*$/.test(code.slice(0, opening));
  if (code.endsWith(')')) {
    const prefix = code.slice(0, opening).trimEnd();
    if (/\b(?:if|while|for|switch|catch|match|fn|func|init)\s*$/.test(prefix) ||
        /\b(?:fn|func)\s+\w+$/.test(prefix)) return false;
    return /[\w)\]]$/.test(prefix);
  }
  return true;
}
module.exports = { needsSemicolon };
