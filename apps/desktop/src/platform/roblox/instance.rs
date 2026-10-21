use super::*;

impl<'a> Instance<'a> {
    pub(crate) fn primary_part(&self) -> Result<Option<Self>, ProcessError> {

        let address = read_value(self.process, add(self.address, offsets::model::primary_part())?)?;
        Ok((address != 0).then(|| Self::new(self.process, address)))

    }

    pub(crate) fn transparency(&self) -> Result<f32, ProcessError> {

        read_value(self.process, add(self.address, offsets::base_part::transparency())?)

    }

    pub(crate) fn typed_attribute(&self, name: &str) -> Result<Option<AttributeValue>, ProcessError> {

        typed_attributes::read_one(self.process, self.address, name)

    }

    pub(crate) fn attribute_write_target(&self, name: &str) -> Result<Option<AttributeWriteTarget>, ProcessError> {

        typed_attributes::write_target(self.process, self.address, name)

    }

    pub fn new(process: &'a dyn ProcessIo, address: usize) -> Self {

        Self { process, address }

    }

    pub fn name(&self) -> Result<String, ProcessError> {

        let container: usize = read_value(self.process, add(self.address, offsets::instance::name_container())?)?;
        if container == 0 {
            return Ok(String::new());
        }
        read_string(self.process, add(container, offsets::instance::name())?)

    }

    pub fn class(&self) -> Result<String, ProcessError> {

        let descriptor: usize = read_value(self.process, add(self.address, offsets::instance::class_descriptor())?)?;
        if descriptor == 0 {
            return Ok(String::new());
        }
        let name: usize = read_value(self.process, add(descriptor, offsets::instance::class_name())?)?;
        if name == 0 {
            return Ok(String::new());
        }
        read_string(self.process, name)

    }

    pub fn parent(&self) -> Result<Option<Self>, ProcessError> {

        let address = read_value(self.process, add(self.address, offsets::instance::parent())?)?;
        Ok((address != 0).then(|| Self::new(self.process, address)))

    }

    pub fn model(&self) -> Result<Option<Self>, ProcessError> {

        let address = read_value(self.process, add(self.address, offsets::player::model_instance())?)?;
        Ok((address != 0).then(|| Self::new(self.process, address)))

    }

    pub fn position(&self) -> Result<Option<Vec3>, ProcessError> {

        let primitive: usize = read_value(self.process, add(self.address, offsets::base_part::primitive())?)?;
        if primitive == 0 {
            return Ok(None);
        }
        read_value(self.process, add(primitive, offsets::primitive::position())?).map(Some)

    }

    pub fn primitive(&self) -> Result<Option<usize>, ProcessError> {

        let primitive: usize = read_value(self.process, add(self.address, offsets::base_part::primitive())?)?;
        Ok((primitive != 0).then_some(primitive))

    }

    #[allow(dead_code)]
    pub fn rotation(&self) -> Result<Option<Mat3>, ProcessError> {

        let Some(primitive) = self.primitive()? else {
            return Ok(None);
        };
        read_value(self.process, add(primitive, offsets::primitive::rotation())?).map(Some)

    }

    pub fn velocity(&self) -> Result<Option<Vec3>, ProcessError> {

        let primitive: usize = read_value(self.process, add(self.address, offsets::base_part::primitive())?)?;
        if primitive == 0 {
            return Ok(None);
        }
        read_value(self.process, add(primitive, offsets::primitive::assembly_linear_velocity())?).map(Some)

    }

    #[allow(dead_code)]
    pub fn size(&self) -> Result<Option<Vec3>, ProcessError> {

        let primitive: usize = read_value(self.process, add(self.address, offsets::base_part::primitive())?)?;
        if primitive == 0 {
            return Ok(None);
        }
        read_value(self.process, add(primitive, offsets::primitive::size())?).map(Some)

    }
}
