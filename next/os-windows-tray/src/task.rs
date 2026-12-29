//! The start at sign-in with the rights of an administrator: a task of the Task
//! Scheduler, in the form its own program reads.

/// Its name in the Task Scheduler.
pub const NAME: &str = "keyrx";

/// `user` is the number of the user (`S-1-5-21-...`), `program` a full path.
#[must_use]
pub fn xml(user: &str, program: &str, arguments: &str) -> String {
    let (program, arguments) = (escaped(program), escaped(arguments));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Starts keyrx when you sign in, so that it also works in windows of an administrator.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{program}</Command>
      <Arguments>{arguments}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_cannot_leave_its_place() {
        let task = xml("S-1-5-21-1", r"C:\R&D <x>\keyrx-tray.exe", "--at-sign-in");
        assert!(task.contains(r"<Command>C:\R&amp;D &lt;x&gt;\keyrx-tray.exe</Command>"));
        assert_eq!(task.matches("<UserId>S-1-5-21-1</UserId>").count(), 2);
    }
}
