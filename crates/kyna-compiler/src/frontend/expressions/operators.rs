use super::*;
impl Value {
    pub fn require(self, expected: Type, at: Token<'_>) -> Result<Expr, Diagnostic> {
        if self.ty == expected || matches!(self.ty, Type::Narrow(_)) && expected == Type::Int {
            Ok(self.expr)
        } else if expected == Type::U64
            && (matches!(self.expr, Expr::Int(n) if n>=0)
                || matches!(self.ty,Type::Narrow(w) if !w.signed))
        {
            Ok(Expr::Builtin(
                super::super::Builtin {
                    result: Type::U64,
                    runtime: "to_u64",
                },
                vec![self.boxed()],
            ))
        } else if expected == Type::F32
            && self.ty == Type::Float
            && (matches!(self.expr, Expr::Float(_))
                || matches!(&self.expr,Expr::FloatMul(a,b) if matches!(**a,Expr::Float(-1.0)) && matches!(**b,Expr::Float(_))))
        {
            if matches!(self.expr,Expr::Float(n) if !(n as f32).is_finite()) {
                return Err(at.coded("KSEM1604", "literal outside f32 range"));
            }
            Ok(Expr::Builtin(
                super::super::Builtin {
                    result: Type::F32,
                    runtime: "to_f32",
                },
                vec![self.boxed()],
            ))
        } else if self.ty == Type::F32 && expected == Type::Float {
            Ok(Expr::Builtin(
                super::super::Builtin {
                    result: Type::Float,
                    runtime: "to_f64",
                },
                vec![self.expr],
            ))
        } else if let Type::Narrow(width) = expected {
            if self.ty == Type::Any {
                return Ok(Expr::UnboxValue(expected, Box::new(self.expr)));
            }
            if let Type::Narrow(source) = self.ty {
                if width.contains(source) {
                    return Ok(self.expr);
                }
            }
            let literal = match &self.expr {
                Expr::Int(n) => Some(*n),
                Expr::Sub(a, b) if matches!(**a, Expr::Int(0)) => match **b {
                    Expr::Int(n) => n.checked_neg(),
                    _ => None,
                },
                _ => None,
            };
            if let Some(n) = literal {
                if !width.range().contains(&n) {
                    return Err(at.coded(
                        "KSEM1604",
                        format!("integer literal outside {expected} range"),
                    ));
                }
                return Ok(self.expr);
            }
            Err(at.coded(
                "KSEM1505",
                format!("expected {expected}, found {}", self.ty),
            ))
        } else if let Type::Optional(inner) = expected {
            if self.ty == Type::Any {
                Ok(Expr::UnboxValue(expected, Box::new(self.expr)))
            } else if inner.accepts(self.ty) {
                Ok(self.boxed())
            } else {
                Err(at.coded(
                    "KSEM1505",
                    format!("expected {expected}, found {}", self.ty),
                ))
            }
        } else if expected == Type::Num && self.ty.numeric() {
            Ok(self.boxed())
        } else if expected == Type::Array && matches!(self.ty, Type::List(_))
            || expected == Type::Object && matches!(self.ty, Type::Record(_))
        {
            Ok(self.expr)
        } else if expected == Type::Any {
            Ok(self.boxed())
        } else if self.ty == Type::Any {
            Ok(Expr::UnboxValue(expected, Box::new(self.expr)))
        } else {
            Err(at.coded(
                "KSEM1505",
                format!("expected {expected}, found {}", self.ty),
            ))
        }
    }

    pub(super) fn into_number(self, at: Token<'_>) -> Result<Box<Expr>, Diagnostic> {
        match self.ty {
            Type::Int => Ok(Box::new(Expr::ToFloat(Box::new(self.expr)))),
            Type::Float => Ok(Box::new(self.expr)),
            _ => Err(at.error("division requires numeric operands")),
        }
    }

    pub(in crate::frontend) fn binary(
        self,
        op: Token<'_>,
        right: Value,
    ) -> Result<Self, Diagnostic> {
        if matches!(self.ty, Type::U64 | Type::F32 | Type::Bytes)
            || matches!(right.ty, Type::U64 | Type::F32 | Type::Bytes)
        {
            if self.ty != right.ty
                || matches!(op.text, "&&" | "||")
                || self.ty == Type::Bytes && !matches!(op.text, "==" | "!=")
                || self.ty == Type::F32 && op.text == "%"
            {
                return Err(op.coded(
                    "KSEM1602",
                    "unsupported operation or mismatched operand types",
                ));
            }
            let ty = self.ty;
            let mut result =
                Self::new(self.expr, Type::Any).binary(op, Self::new(right.expr, Type::Any))?;
            if result.ty == Type::Any {
                if ty == Type::U64 && op.text == "/" {
                    return Ok(Self::new(
                        Expr::UnboxValue(Type::Float, Box::new(result.expr)),
                        Type::Float,
                    ));
                }
                result.ty = ty;
            }
            return Ok(result);
        }
        if matches!(self.ty, Type::Narrow(_)) || matches!(right.ty, Type::Narrow(_)) {
            if self.ty != right.ty {
                return Err(op.coded("KSEM1602", "fixed-width operands must have the same type"));
            }
            let width = self.ty;
            let result =
                Self::new(self.expr, Type::Int).binary(op, Self::new(right.expr, Type::Int))?;
            return if result.ty == Type::Int {
                Ok(Self::new(
                    Expr::UnboxValue(width, Box::new(result.boxed())),
                    width,
                ))
            } else {
                Ok(result)
            };
        }
        if matches!(op.text, "&&" | "||") {
            let left = Box::new(
                self.require(Type::Bool, op)
                    .map_err(|e| e.with_code("KSEM1601"))?,
            );
            let right = Box::new(
                right
                    .require(Type::Bool, op)
                    .map_err(|e| e.with_code("KSEM1601"))?,
            );
            return Ok(Self::new(
                if op.text == "&&" {
                    Expr::And(left, right)
                } else {
                    Expr::Or(left, right)
                },
                Type::Bool,
            ));
        }
        if self.ty.dynamic()
            || right.ty.dynamic()
            || matches!(op.text, "==" | "!=")
                && (self.ty != right.ty && !(self.ty.numeric() && right.ty.numeric())
                    || matches!(
                        self.ty,
                        Type::Array
                            | Type::List(_)
                            | Type::Record(_)
                            | Type::Class(_)
                            | Type::Object
                            | Type::Null
                            | Type::Void
                    ))
        {
            let operator = match op.text {
                "+" => BinaryOp::Add,
                "-" => BinaryOp::Sub,
                "*" => BinaryOp::Mul,
                "/" => BinaryOp::Div,
                "%" => BinaryOp::Rem,
                _ => BinaryOp::Compare(comparison(op.text)),
            };
            let ty = if matches!(operator, BinaryOp::Compare(_)) {
                Type::Bool
            } else {
                Type::Any
            };
            return Ok(Self::new(
                Expr::DynamicBinary(operator, Box::new(self.boxed()), Box::new(right.boxed())),
                ty,
            ));
        }
        if op.text == "+" && (self.ty == Type::Text || right.ty == Type::Text) {
            return Ok(Self::new(
                Expr::Concat(Box::new(self.expr), Box::new(right.expr)),
                Type::Text,
            ));
        }
        if matches!(op.text, "+" | "-" | "*") && (self.ty == Type::Float || right.ty == Type::Float)
        {
            let left = self.into_number(op)?;
            let right = right.into_number(op)?;
            let expr = match op.text {
                "+" => Expr::FloatAdd(left, right),
                "-" => Expr::FloatSub(left, right),
                _ => Expr::FloatMul(left, right),
            };
            return Ok(Self::new(expr, Type::Float));
        }
        if matches!(op.text, "+" | "-" | "*" | "%") {
            if op.text == "%" && (self.ty != Type::Int || right.ty != Type::Int) {
                return Err(op.coded("KSEM1603", "remainder requires integer operands"));
            }
            let left = Box::new(self.require(Type::Int, op)?);
            let right = Box::new(right.require(Type::Int, op)?);
            let expr = match op.text {
                "+" => Expr::Add(left, right),
                "-" => Expr::Sub(left, right),
                "%" => Expr::Rem(left, right),
                _ => Expr::Mul(left, right),
            };
            return Ok(Self::new(expr, Type::Int));
        }
        if op.text == "/" {
            return Ok(Self::new(
                Expr::Div(self.into_number(op)?, right.into_number(op)?),
                Type::Float,
            ));
        }
        let numeric = Type::numeric;
        let comparison = comparison(op.text);
        if !(numeric(self.ty) && numeric(right.ty)
            || self.ty == right.ty && matches!(comparison, Comparison::Eq | Comparison::Ne))
        {
            return Err(op.coded("KSEM1602", "unsupported comparison for these operand types"));
        }
        Ok(Self::new(
            Expr::Compare(
                comparison,
                Box::new(self.expr),
                Box::new(right.expr),
                if self.ty == Type::Int && right.ty == Type::Int {
                    super::super::IntegerComparison::BothIntegers
                } else {
                    super::super::IntegerComparison::Other
                },
            ),
            Type::Bool,
        ))
    }
}
