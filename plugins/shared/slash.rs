//! Slash commands that last as long as the plugin. Their values reach
//! `Plugin::command` as one line.

use crate::{
   base::keep,
   sunbird::plugin::commands::{
      Choice,
      ChoiceValue,
      CommandOption,
      CommandShape,
      DeclareError,
      declare_command,
   },
};

pub fn add(
   tag: impl Into<u32>,
   name: &str,
   description: &str,
   options: Vec<CommandOption>,
) -> Result<(), String> {
   let shape = CommandShape::Options(options);
   let command = declare_command(tag.into(), name, description, None, &shape).map_err(|err| {
      let why = match err {
         DeclareError::NotOnThisPlatform => "not here".to_owned(),
         DeclareError::Taken => "taken".to_owned(),
         DeclareError::InvalidParameter(why) => why,
      };
      format!("/{name}: {why}")
   })?;
   keep(command);
   Ok(())
}

pub fn typed(name: &str, description: &str, required: bool) -> CommandOption {
   CommandOption {
      name: name.to_owned(),
      description: description.to_owned(),
      required,
      ..CommandOption::default()
   }
}

/// An option that takes one of `values`.
pub fn picked(name: &str, description: &str, required: bool, values: &[&str]) -> CommandOption {
   CommandOption {
      choices: values
         .iter()
         .map(|&value| {
            Choice {
               name:  value.to_owned(),
               value: ChoiceValue::Text(value.to_owned()),
            }
         })
         .collect(),
      ..typed(name, description, required)
   }
}
