// Copyright 2020
package example;
import com.android.tools.lint.detector.api.Detector;
import com.android.tools.lint.client.api.IssueRegistry;
class Example extends Detector {}
abstract class MyRegistry extends IssueRegistry {}
class Other {}
class Inherited extends Example {}
@SuppressWarnings("LintImplUseKotlin")
class Ignored extends Detector {}
