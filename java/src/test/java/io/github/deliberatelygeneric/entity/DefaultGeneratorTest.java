package io.github.deliberatelygeneric.entity;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.charset.StandardCharsets;
import java.nio.file.Paths;
import org.junit.jupiter.api.Test;

/** The default generator reads the real environment once, so it is tested in a child JVM. */
class DefaultGeneratorTest {

  /** Prints what two calls to the default generator do. */
  public static final class Child {
    public static void main(String[] args) {
      for (int i = 0; i < 2; i++) {
        try {
          System.out.println("node " + Entities.parse(Entities.generate("user")).node());
        } catch (Throwable t) {
          System.out.println(
              t instanceof EntityException ? ((EntityException) t).code() : t.getClass().getName());
        }
      }
      System.out.println(Entities.isValid("user_00000000000"));
    }
  }

  private static String run(String nodeId) throws Exception {
    ProcessBuilder pb =
        new ProcessBuilder(
            Paths.get(System.getProperty("java.home"), "bin", "java").toString(),
            "-cp",
            System.getProperty("java.class.path"),
            Child.class.getName());
    pb.environment().put(Entity.NODE_ENV, nodeId);
    pb.redirectError(ProcessBuilder.Redirect.INHERIT);
    Process p = pb.start();
    String out = new String(p.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
    assertEquals(0, p.waitFor());
    return out.replace("\r", "");
  }

  @Test
  void badNodeEnvIsAnEntityExceptionEveryTime() throws Exception {
    assertEquals("INVALID_NODE\nINVALID_NODE\ntrue\n", run("abc"));
  }

  @Test
  void nodeEnvIsUsed() throws Exception {
    assertEquals("node 7\nnode 7\ntrue\n", run("7"));
  }
}
