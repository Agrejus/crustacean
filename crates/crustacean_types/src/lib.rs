#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Integer,
    Decimal,
    Boolean,
    Text,
    Nothing,
    Function(Vec<Type>, Box<Type>),
    Pair(Box<Type>, Box<Type>),
    Task(Box<Type>),
    Named(String),
    Applied(String, Vec<Type>),
    TypeParam(String),
    List(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Optional(Box<Type>),
    Result(Box<Type>, Box<Type>),
}

impl Type {
    pub fn is_assignable_from(&self, other: &Type) -> bool {
        self == other
    }

    pub fn is_primitive(&self) -> bool {
        matches!(
            self,
            Type::Integer | Type::Decimal | Type::Boolean | Type::Text | Type::Nothing
        )
    }

    pub fn display_name(&self) -> String {
        match self {
            Type::Integer => String::from("integer"),
            Type::Decimal => String::from("decimal"),
            Type::Boolean => String::from("boolean"),
            Type::Text => String::from("text"),
            Type::Nothing => String::from("nothing"),
            Type::Function(parameters, return_type) => {
                if parameters.is_empty() {
                    format!("function returning {}", return_type.display_name())
                } else {
                    format!(
                        "function taking {} returning {}",
                        parameters
                            .iter()
                            .map(Type::display_name)
                            .collect::<Vec<_>>()
                            .join(" and "),
                        return_type.display_name()
                    )
                }
            }
            Type::Pair(first, second) => {
                format!(
                    "pair of {} and {}",
                    first.display_name(),
                    second.display_name()
                )
            }
            Type::Task(inner) => format!("task of {}", inner.display_name()),
            Type::Named(name) => name.clone(),
            Type::Applied(name, arguments) => format!(
                "{} of {}",
                name,
                arguments
                    .iter()
                    .map(Type::display_name)
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
            Type::TypeParam(name) => name.clone(),
            Type::List(item) => format!("list of {}", item.display_name()),
            Type::Map(key, value) => {
                format!("map of {} to {}", key.display_name(), value.display_name())
            }
            Type::Optional(inner) => format!("optional {}", inner.display_name()),
            Type::Result(ok, error) => {
                format!("result of {} or {}", ok.display_name(), error.display_name())
            }
        }
    }
}
