-keep class org.mozilla.javascript.** { *; }
-keep class org.mozilla.classfile.ClassFileWriter
-keep class org.schabi.newpipe.extractor.timeago.patterns.** { *; }
# NewPipe uses Rhino's interpreted mode, not desktop Java bean / invokedynamic support.
# These match the upstream NewPipe Android application's Rhino rules.
-dontwarn org.mozilla.javascript.JavaToJSONConverters
-dontwarn javax.script.**
-dontwarn jdk.dynalink.**
-dontwarn org.mozilla.javascript.tools.**
-keepattributes Signature,InnerClasses,EnclosingMethod
