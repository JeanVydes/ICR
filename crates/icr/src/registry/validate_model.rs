//! Checking entity references against the records a dataset contains.

use crate::{
    identity::ModelKey,
    knowledge::Knowledge,
    registry::{ModelIndex, RegistryError},
};

/// Checks every established or disputed model reference of a knowledge value.
///
/// # Errors
///
/// Returns [`RegistryError::MissingReference`] when a referenced model is not in
/// the dataset.
pub fn check_model_knowledge(
    knowledge: &Knowledge<ModelKey>,
    models: &ModelIndex,
    context: &str,
) -> Result<(), RegistryError> {
    match knowledge {
        Knowledge::Unknown => Ok(()),
        Knowledge::Established(claim) => check_model(claim.value(), models, context),
        Knowledge::Disputed(dispute) => {
            for alternative in dispute.alternatives() {
                check_model(alternative.value(), models, context)?;
            }
            Ok(())
        }
    }
}

/// Checks one model key reference.
fn check_model(key: &ModelKey, models: &ModelIndex, context: &str) -> Result<(), RegistryError> {
    if models.contains_key(key) {
        Ok(())
    } else {
        Err(RegistryError::MissingReference {
            from: context.to_owned(),
            to: format!("model {key}"),
        })
    }
}
