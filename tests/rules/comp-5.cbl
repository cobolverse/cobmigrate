       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 REC.
           05 A PIC S9(9) COMP-5 VALUE -7.
           05 B PIC 9(4) COMP-5 VALUE 12.
       01 E PIC -(5)9.
       01 L PIC 99.
       PROCEDURE DIVISION.
       MAIN-PARA.
           ADD 1 TO A
           MOVE A TO E
           DISPLAY E
           MOVE B TO E
           DISPLAY E
           MOVE FUNCTION LENGTH(REC) TO L
           DISPLAY L
           STOP RUN.
