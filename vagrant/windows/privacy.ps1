# Every optional choice about data: "do not send". Runs twice: before anybody signs in (specialize, for the machine) and
# at the first sign-in (for the user). All values are Microsoft's documented policies. What Windows sends all the same
# stands in README.md.
$ErrorActionPreference = 'Stop'
$settings = @(
    # Key, name, value, what it switches off
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection', 'AllowTelemetry', 0),              # diagnostic data
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection', 'DoNotShowFeedbackNotifications', 1), # feedback
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo', 'DisabledByGroupPolicy', 1),      # advertising id
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\LocationAndSensors', 'DisableLocation', 1),         # location
    @('HKLM:\SOFTWARE\Policies\Microsoft\FindMyDevice', 'AllowFindMyDevice', 0),                     # find my device
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\TextInput', 'AllowLinguisticDataCollection', 0),    # inking and typing
    @('HKLM:\SOFTWARE\Policies\Microsoft\InputPersonalization', 'AllowInputPersonalization', 0),     # online speech
    @('HKLM:\SOFTWARE\Policies\Microsoft\InputPersonalization', 'RestrictImplicitTextCollection', 1), # typing history
    @('HKLM:\SOFTWARE\Policies\Microsoft\InputPersonalization', 'RestrictImplicitInkCollection', 1), # inking history
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\System', 'PublishUserActivities', 0),               # activity history
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\System', 'UploadUserActivities', 0),                # activity history
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\CloudContent', 'DisableWindowsConsumerFeatures', 1), # suggested apps
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\Windows Error Reporting', 'Disabled', 1),           # error reports
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI', 'DisableAIDataAnalysis', 1),            # Recall snapshots
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows Defender\Spynet', 'SpynetReporting', 0),            # Defender cloud
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows Defender\Spynet', 'SubmitSamplesConsent', 2),       # Defender samples
    # The page with these choices needs no answer any more: all are "no" already.
    @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE', 'DisablePrivacyExperience', 1),
    @('HKCU:\SOFTWARE\Policies\Microsoft\Windows\CloudContent', 'DisableTailoredExperiencesWithDiagnosticData', 1),
    @('HKCU:\SOFTWARE\Policies\Microsoft\Windows\Explorer', 'DisableSearchBoxSuggestions', 1)        # search on the web
)
foreach ($setting in $settings) {
    $key, $name, $value = $setting
    if (-not (Test-Path $key)) { New-Item -Force $key | Out-Null }
    New-ItemProperty -Force $key $name -Value $value -PropertyType DWord | Out-Null
}
