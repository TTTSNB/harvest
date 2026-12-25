# Chooses a folder in the system's own window "Select Folder" that the app has opened: the path is typed
# into its field and its button is pressed, through UI Automation. The folder must be there.
# A failure says what the window held (names and kinds of its parts, never a file's content).
param([Parameter(Mandatory)][string]$Path, [int]$Seconds = 30)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$element = [System.Windows.Automation.AutomationElement]
$type = [System.Windows.Automation.ControlType]
$property = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]

function Find-Window {
  foreach ($id in @(Get-Process harvest -ErrorAction SilentlyContinue | ForEach-Object Id)) {
    $both = [System.Windows.Automation.AndCondition]::new(
      [System.Windows.Automation.PropertyCondition]::new($property::ProcessIdProperty, $id),
      [System.Windows.Automation.PropertyCondition]::new($property::ClassNameProperty, '#32770'))
    $found = $element::RootElement.FindFirst($scope::Children, $both)
    if ($found) { return $found }
  }
}

function Describe($window) {
  $all = $window.FindAll($scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
  @($all | Select-Object -First 80 | ForEach-Object { "  $($_.Current.ControlType.ProgrammaticName) '$($_.Current.Name)' $($_.Current.ClassName)" }) -join "`n"
}

$end = (Get-Date).AddSeconds($Seconds)
$window = $null
while (-not $window -and (Get-Date) -lt $end) {
  $window = Find-Window
  if (-not $window) { Start-Sleep -Milliseconds 250 }
}
if (-not $window) {
  $seen = @(Get-Process harvest -ErrorAction SilentlyContinue).Count
  throw "choose: no window of class #32770 in $Seconds s ($seen harvest processes)"
}
Write-Host "choose: the window is '$($window.Current.Name)'"

# The field "Folder:", an edit (inside a combo box in some versions of Windows).
$boxes = $window.FindAll($scope::Descendants, [System.Windows.Automation.OrCondition]::new(
  [System.Windows.Automation.PropertyCondition]::new($property::ControlTypeProperty, $type::Edit),
  [System.Windows.Automation.PropertyCondition]::new($property::ControlTypeProperty, $type::ComboBox)))
$field = @($boxes | Where-Object { $_.Current.Name -like 'Folder*' } | Sort-Object { $_.Current.ControlType.ProgrammaticName -ne 'ControlType.Edit' }) | Select-Object -First 1
if (-not $field) { throw "choose: no field called Folder in the window. It holds:`n$(Describe $window)" }
$field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($Path)

$buttons = $window.FindAll($scope::Descendants, [System.Windows.Automation.PropertyCondition]::new($property::ControlTypeProperty, $type::Button))
$select = @($buttons | Where-Object { $_.Current.Name -in 'Select Folder', 'Select folder' }) | Select-Object -First 1
if (-not $select) { throw "choose: no button Select Folder in the window. It holds:`n$(Describe $window)" }
$select.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()

$gone = (Get-Date).AddSeconds(15)
while ((Find-Window) -and (Get-Date) -lt $gone) { Start-Sleep -Milliseconds 250 }
if (Find-Window) { throw "choose: the window is still there 15 s after Select Folder. It holds:`n$(Describe (Find-Window))" }
Write-Host 'choose: done'
